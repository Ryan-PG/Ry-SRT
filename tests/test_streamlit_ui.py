"""Streamlit web UI end to end (headless AppTest): the page must render with defaults, refuse to start with invalid
subtitle settings, and offer the SRT download next to the transcript once a recording has ended.
Run: python -m unittest discover -s tests"""
import logging
import sys
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
logging.disable(logging.CRITICAL)

from streamlit.testing.v1 import AppTest

from subtitle_srt import SrtStore, SubtitleSettings

APP = str(Path(__file__).resolve().parents[1] / 'tinyasr_streamlit.py')


def page():
    return AppTest.from_file(APP, default_timeout=60).run()


class StreamlitUiTests(unittest.TestCase):
    def test_renders_with_defaults(self):
        at = page()
        self.assertEqual([list(e.values)[:1] for e in at.exception], [])
        self.assertEqual([b.label for b in at.download_button], [])
        self.assertFalse([b for b in at.button if 'Start recording' in b.label][0].disabled)
        self.assertEqual({w.label: w.value for w in at.number_input if w.key.startswith('srt')}, {
            'Min words': 4, 'Max words': 8, 'Max duration (s)': 5.0, 'Pause gap (s)': 0.6,
            'Max characters per line': 42, 'Max lines': 2, 'Save to disk every (s)': 5})

    def test_invalid_settings_block_recording(self):
        at = page()
        at.number_input(key='srt_min_words').set_value(10)
        at.number_input(key='srt_max_words').set_value(5).run()
        self.assertIn('Maximum words must be greater than or equal to minimum words.', [x.value for x in at.error])
        self.assertTrue([b for b in at.button if 'Start recording' in b.label][0].disabled)
        at.number_input(key='srt_max_words').set_value(12).run()
        self.assertEqual([x.value for x in at.error], [])
        self.assertFalse([b for b in at.button if 'Start recording' in b.label][0].disabled)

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
