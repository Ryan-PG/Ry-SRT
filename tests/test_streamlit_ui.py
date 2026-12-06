"""Streamlit web UI end to end (headless AppTest): the page must render with defaults, refuse to start with invalid
subtitle settings, and offer the SRT download next to the transcript once a recording has ended.
Runs against a fake engine, model and microphone, so it needs no native build, no model download and no audio device.
Run: python -m unittest discover -s tests"""
import logging
import sys
import tempfile
import unittest
import unittest.mock
from pathlib import Path
from types import SimpleNamespace

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
logging.disable(logging.CRITICAL)

import sounddevice as sd
from streamlit.testing.v1 import AppTest

import tinyasr_core as core
from subtitle_srt import SrtStore, SubtitleSettings

APP = str(Path(__file__).resolve().parents[1] / 'tinyasr_streamlit.py')


class FakeEngine:
    """Stands in for the native engine when the page reads the model's language codes."""

    languages = ['en', 'fa']

    def __init__(self, path, threads):
        pass

    def close(self):
        pass


def fake_devices(*args):
    device = {'name': 'Fake Mic', 'max_input_channels': 1, 'default_samplerate': 48000}
    return device if args else [device]


def page():
    return AppTest.from_file(APP, default_timeout=60).run()


def start_button(at):
    return [b for b in at.button if 'Start recording' in b.label][0]


class StreamlitUiTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.temp = tempfile.TemporaryDirectory()
        root = Path(cls.temp.name)
        (root / 'lib').mkdir()
        (root / 'models').mkdir()
        (root / 'lib' / core.LIBNAME).write_bytes(b'dll')
        (root / 'models' / 'en-fa.tzf').write_bytes(b'TZF' + bytes(2000))
        (root / 'models' / 'silero_vad.onnx').write_bytes(b'\x08' + bytes(2000))
        cls.patches = [
            unittest.mock.patch.object(core, 'ROOT', root),
            unittest.mock.patch.object(core, 'LIB', root / 'lib' / core.LIBNAME),
            unittest.mock.patch.object(core, 'MODELS', root / 'models'),
            unittest.mock.patch.object(core, 'Engine', FakeEngine),
            unittest.mock.patch.object(sd, 'query_devices', fake_devices),
        ]
        for patch in cls.patches:
            patch.start()

    @classmethod
    def tearDownClass(cls):
        for patch in reversed(cls.patches):
            patch.stop()
        cls.temp.cleanup()

    def test_renders_with_defaults(self):
        at = page()
        self.assertEqual([list(e.values)[:1] for e in at.exception], [])
        self.assertEqual([b.label for b in at.download_button], [])
        self.assertFalse(start_button(at).disabled)
        self.assertEqual({w.label: w.value for w in at.number_input if w.key.startswith('srt')}, {
            'Min words': 4, 'Max words': 8, 'Max duration (s)': 5.0, 'Pause gap (s)': 0.6,
            'Max characters per line': 42, 'Max lines': 2, 'Save to disk every (s)': 5})

    def test_without_the_engine_recording_is_blocked(self):
        missing = Path(self.temp.name) / 'lib' / 'missing' / core.LIBNAME
        with unittest.mock.patch.object(core, 'LIB', missing):
            at = page()
        self.assertTrue(start_button(at).disabled)
        self.assertIn('Build the engine once before recording.', [x.value for x in at.warning])
        self.assertTrue(all(b.disabled for b in at.download_button))

    def test_invalid_settings_block_recording(self):
        at = page()
        at.number_input(key='srt_min_words').set_value(10)
        at.number_input(key='srt_max_words').set_value(5).run()
        self.assertIn('Maximum words must be greater than or equal to minimum words.', [x.value for x in at.error])
        self.assertTrue(start_button(at).disabled)
        at.number_input(key='srt_max_words').set_value(12).run()
        self.assertEqual([x.value for x in at.error], [])
        self.assertFalse(start_button(at).disabled)

    def test_finished_recording_offers_both_downloads(self):
        folder = Path(tempfile.mkdtemp())
        store = SrtStore(folder, SubtitleSettings(min_words=1, max_words=3))
        store.update([{'text': t, 'start': i, 'end': i + 0.8} for i, t in enumerate(['سلام', 'دنیا'])], True)
        finished = SimpleNamespace(
            thread=SimpleNamespace(is_alive=lambda: False), heartbeat=0.0, state='Stopped', error='', srt=store,
            snapshot=lambda: ('سلام دنیا', '', 2.0, 0.5))
        empty = SrtStore(folder, SubtitleSettings())
        at = page()
        at.session_state['recorder'] = finished
        at.run()
        self.assertEqual([(b.label, b.disabled) for b in at.download_button],
                         [('Download transcript (.txt)', False), ('Download subtitles (.srt)', False)])
        self.assertIn(store.path.name, [c.value for c in at.caption if 'Subtitles file' in c.value][0])
        self.assertTrue(any('00:00:00,000' in m.value for m in at.markdown))
        at.session_state['recorder'] = SimpleNamespace(**{**vars(finished), 'srt': empty})
        at.run()
        self.assertEqual([(b.label, b.disabled) for b in at.download_button],
                         [('Download transcript (.txt)', False), ('Download subtitles (.srt)', True)])


if __name__ == '__main__':
    unittest.main()
