"""Local streaming ASR with tinyasr. Python 3.10+.
Install: python -m pip install -r requirements.txt
Run: python -m streamlit run tinyasr_streamlit.py --server.address 127.0.0.1
Native build requires Git, stable Rust and a C linker (MSVC on Windows).
Upstream: https://github.com/dkaraush/tinyasr (GPL-3.0-or-later).
"""
import html
import os
import subprocess
import sys
import time
from pathlib import Path

import streamlit as st
from streamlit.runtime import exists as streamlit_is_running

if __name__ == '__main__' and not streamlit_is_running():
    raise SystemExit(subprocess.call([
        sys.executable, '-m', 'streamlit', 'run', str(Path(__file__).resolve()),
        '--server.address', '127.0.0.1',
    ]))

import sounddevice as sd

from subtitle_srt import SrtStore, SubtitleSettings, format_timestamp, validate_settings, words_text
from tinyasr_core import (BASE, CATALOG, LIB, MODELS, RATE, ROOT, Engine, Recorder, build_engine, fetch_model,
                          valid_model)

st.set_page_config(page_title='tinyasr Local STT', page_icon='🎙️', layout='wide')
st.title('🎙️ tinyasr | Local Speech-to-Text')
st.caption('Native streaming inference · 16 kHz microphone · No audio sent to a cloud API')
ROOT.mkdir(exist_ok=True)
MODELS.mkdir(exist_ok=True)
if 'recorder' not in st.session_state:
    st.session_state.recorder = None
rec = st.session_state.recorder
busy = bool(rec and rec.thread.is_alive())
if rec:
    rec.heartbeat = time.monotonic()

with st.sidebar:
    st.header('1. Native engine')
    if LIB.is_file():
        st.success('Engine installed')
    else:
        st.warning('Build the engine once before recording.')
    if st.button('Build native engine', disabled=busy or LIB.is_file()):
        try:
            with st.spinner('Cloning and compiling Rust engine…'):
                build_engine()
            st.rerun()
        except Exception as e:
            st.error(str(e))
            if isinstance(e, subprocess.CalledProcessError):
                st.code(e.stderr or '')
    st.caption(str(LIB))
    st.header('2. Model manager')
    model = st.selectbox('Model', list(CATALOG), format_func=lambda k: f'{k} — {CATALOG[k][0]} ({CATALOG[k][1]} MiB)', disabled=busy)
    model_path = MODELS / (model + '.tzf')
    ready = valid_model(model_path) and valid_model(MODELS / 'silero_vad.onnx')
    if ready:
        st.success(f'Installed: {model_path.stat().st_size / 1048576:.1f} MiB unpacked')
    if st.button('Download selected model + VAD', disabled=busy or ready):
        bar = st.progress(0.0)
        try:
            fetch_model(model + '.tzf', lambda x, msg: bar.progress(x, text=msg))
            fetch_model('silero_vad.onnx', lambda x, msg: bar.progress(x, text=msg))
            st.rerun()
        except Exception as e:
            st.error(f'Download failed: {e}')
    if st.button('Delete selected model', disabled=busy or not model_path.exists()):
        model_path.unlink(missing_ok=True)
        st.rerun()
    st.header('3. Recognition settings')
    # Query the real language codes from the model only when requested/changed.
    if ready and LIB.is_file() and not busy:
        key = str(model_path) + str(model_path.stat().st_mtime_ns)
        if st.session_state.get('lang_key') != key:
            engine = None
            try:
                engine = Engine(model_path, 1)
                st.session_state.lang_codes = engine.languages
                st.session_state.lang_key = key
            except Exception as e:
                st.error(f'Model load failed: {e}')
            finally:
                if engine:
                    engine.close()
    valid = ready and LIB.is_file() and st.session_state.get('lang_key') == (str(model_path) + str(model_path.stat().st_mtime_ns) if model_path.exists() else '')
    codes = st.session_state.get('lang_codes', []) if valid else []
    options = ['Auto (within model)'] + codes
    lang = st.selectbox('Recognition language', options, index=options.index('fa') if 'fa' in options else 0, key='language_' + model, disabled=busy)
    threads = st.slider('CPU threads', 1, max(2, min(8, os.cpu_count() or 2)), 2, disabled=busy)
    beam = st.selectbox('Final-pass beam width', [1, 4], index=1, disabled=busy)
    low_cpu = st.checkbox('Low CPU mode', disabled=busy)
    try:
        devices = {i: d['name'] for i, d in enumerate(sd.query_devices()) if d['max_input_channels'] > 0}
    except Exception as e:
        devices = {}
        st.error(f'Microphone error: {e}')
    device = st.selectbox('Microphone', [None] + list(devices), format_func=lambda i: 'System default' if i is None else devices[i], disabled=busy)
    try:
        device_rate = round(sd.query_devices(device, 'input')['default_samplerate'])
    except Exception:
        device_rate = RATE
    st.caption(f'Model directory: {MODELS}')
    st.header('4. Subtitles (SRT)')
    with st.expander('Subtitle settings', expanded=not busy):
        a, b = st.columns(2)
        min_words = a.number_input('Min words', 1, 50, 4, disabled=busy, key='srt_min_words')
        max_words = b.number_input('Max words', 1, 50, 8, disabled=busy, key='srt_max_words')
        max_duration = a.number_input('Max duration (s)', 0.5, 60.0, 5.0, 0.5, disabled=busy, key='srt_max_duration')
        pause_gap = b.number_input('Pause gap (s)', 0.0, 10.0, 0.6, 0.1, disabled=busy, key='srt_pause_gap')
        max_chars = a.number_input('Max characters per line', 8, 200, 42, disabled=busy, key='srt_max_chars')
        max_lines = b.number_input('Max lines', 1, 4, 2, disabled=busy, key='srt_max_lines')
        save_interval = a.number_input('Save to disk every (s)', 1, 120, 5, disabled=busy, key='srt_save_interval')
    srt_settings = SubtitleSettings(int(min_words), int(max_words), float(max_duration), int(max_chars), int(max_lines), float(pause_gap))
    srt_errors = validate_settings(srt_settings, float(save_interval))
    folder = st.text_input('Subtitle folder (blank = app folder /subtitles)', disabled=busy, key='srt_folder').strip()
    srt_folder = (ROOT / 'subtitles') if not folder else Path(folder).expanduser().resolve()
    st.caption(f'SRT files: {srt_folder}')
    for problem in srt_errors:
        st.error(problem)

with st.expander('Available models', expanded=False):
    st.dataframe([{'Model': k, 'Languages': v[0], 'Download (MiB)': v[1], 'Installed': valid_model(MODELS / (k + '.tzf'))} for k,v in CATALOG.items()], hide_index=True, width='stretch')

left, right = st.columns(2)
if left.button('▶ Start recording', type='primary', disabled=busy or not valid or bool(srt_errors), width='stretch'):
    try:
        sd.check_input_settings(device=device, channels=1, samplerate=device_rate, dtype='float32')
        srt = SrtStore(srt_folder, srt_settings, float(save_interval))
        st.session_state.recorder = Recorder(model_path, lang, threads, beam, low_cpu, device, device_rate, srt)
        st.rerun()
    except Exception as e:
        st.error(f'Microphone input is unavailable: {e}')
if right.button('■ Stop and finalize', disabled=not busy, width='stretch'):
    rec.stop_event.set()
    st.rerun()

@st.fragment(run_every=0.25 if busy else None)
def live_panel():
    r = st.session_state.recorder
    if not r:
        st.info('Install the engine and a model, select a microphone, then start recording.')
        return
    r.heartbeat = time.monotonic()
    final, partial, seconds, processing = r.snapshot()
    st.write(f'**{r.state}** · Audio: {seconds:.1f}s · Inference RTF: {processing / seconds if seconds else 0:.2f}')
    if r.error:
        st.warning(r.error)
    st.markdown('<div dir="auto" style="white-space:pre-wrap;min-height:180px;padding:20px;border:1px solid #8885;border-radius:12px;font-size:1.35rem;line-height:1.9">' + html.escape(final) + (' ' if final and partial else '') + '<span style="opacity:.60">' + html.escape(partial) + '</span></div>', unsafe_allow_html=True)
    st.caption('Solid text = committed; lighter text = provisional streaming result. Only committed words go into the transcript and the SRT file.')
    if r.srt:
        if r.srt.error:
            st.warning(r.srt.error)
        if r.srt.subtitles:
            rows = ''.join(f'<div style="margin-bottom:6px"><code dir="ltr">{format_timestamp(s.start)} → {format_timestamp(s.end)}</code> {html.escape(s.text).replace(chr(10), "<br>")}</div>' for s in r.srt.subtitles)
            st.markdown('<div dir="auto" style="max-height:280px;overflow-y:auto;font-size:1.05rem;line-height:1.7">' + rows + '</div>', unsafe_allow_html=True)
        st.caption(f'Subtitles file: {r.srt.path}' + ('' if r.srt.written else ' (written as soon as the first subtitle is complete)'))
    if not r.thread.is_alive() and busy:
        st.rerun()
    if not r.thread.is_alive():
        columns = st.columns(2)
        columns[0].download_button('Download transcript (.txt)', final.encode('utf-8'), 'transcript.txt', 'text/plain', disabled=not final, width='stretch')
        srt_bytes = r.srt.read() if r.srt else None
        columns[1].download_button('Download subtitles (.srt)', srt_bytes or b'', r.srt.path.name if r.srt else 'subtitles.srt', 'application/x-subrip', disabled=not srt_bytes, width='stretch')
        if st.button('Clear transcript'):
            st.session_state.recorder = None
            st.rerun()

live_panel()
st.caption('Engine and model license: GPL-3.0-or-later · https://github.com/dkaraush/tinyasr')
