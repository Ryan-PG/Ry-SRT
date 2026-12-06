"""Recorder (microphone loop) against a fake engine and sound device: the saved SRT must follow committed words
through normal stops and errors. Run: python -m unittest discover -s tests"""
import logging
import sys
import tempfile
import threading
import time
import unittest
from types import SimpleNamespace
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
logging.disable(logging.CRITICAL)

import tinyasr_core as app
from subtitle_srt import SrtStore, SubtitleSettings


def event(kind, text, first=1.0):
    return {'type': kind, 'words' if kind != 'partial' else 'open': [
        {'text': t, 'start': first + i * 0.5, 'end': first + (i + 1) * 0.5 - 0.05} for i, t in enumerate(text.split())]}


class FakeEngine:
    script, finish_events = [], []

    def __init__(self, path, threads):
        pass

    def start(self, *args):
        pass

    def push(self, audio):
        item = FakeEngine.script.pop(0) if FakeEngine.script else []
        if isinstance(item, Exception):
            raise item
        return item() if callable(item) else item

    def finish(self):
        return FakeEngine.finish_events

    def close(self):
        pass


class FakeInputStream:
    """Delivers silence to the Recorder callback every 10 ms while open, like a live microphone."""
    def __init__(self, callback, **kwargs):
        self.callback, self.closed, self.thread = callback, False, None

    def __enter__(self):
        self.thread = threading.Thread(target=self.feed, daemon=True)
        self.thread.start()
        return self

    def feed(self):
        while not self.closed:
            self.callback(np.zeros((160, 1), dtype=np.float32), 160, None, SimpleNamespace(input_overflow=False))
            time.sleep(0.01)

    def __exit__(self, *args):
        self.closed = True
        return False


def record(store):
    """Run a Recorder until the fake engine has delivered its script, then press stop."""
    rec = app.Recorder(Path('model'), 'fa', 1, 1, False, None, app.RATE, store)
    for _ in range(500):
        if not FakeEngine.script or rec.error:
            break
        time.sleep(0.01)
    time.sleep(0.05)
    rec.stop_event.set()
    rec.thread.join(20)
    assert not rec.thread.is_alive()
    return rec


class RecorderSubtitleTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.folder = Path(self.temp.name)
        self.engine, self.stream = app.Engine, app.sd.InputStream
        app.Engine, app.sd.InputStream = FakeEngine, FakeInputStream
        FakeEngine.script, FakeEngine.finish_events = [], []

    def tearDown(self):
        app.Engine, app.sd.InputStream = self.engine, self.stream
        self.temp.cleanup()

    def store(self, settings=None, **kwargs):
        return SrtStore(self.folder, settings or SubtitleSettings(min_words=1, max_words=2, pause_gap=99), **kwargs)

    def files(self):
        return sorted(p.name for p in self.folder.iterdir())

    def test_stop_saves_final_words_only(self):
        FakeEngine.script = [[event('commit', 'a b'), {'type': 'partial', 'open': [{'text': 'موقت', 'start': 3, 'end': 3.5}], 'tail': []}], [event('commit', 'c', 2.5)]]
        FakeEngine.finish_events = [event('commit', 'd', 4.0)]
        store = self.store(interval=3600)
        rec = record(store)
        self.assertEqual(rec.state, 'Stopped')
        self.assertEqual(store.read().decode('utf-8'), '1\n00:00:01,000 --> 00:00:01,950\na b\n\n2\n00:00:02,500 --> 00:00:04,450\nc d\n\n')
        self.assertNotIn('موقت', store.read().decode('utf-8'))
        self.assertEqual(self.files(), [store.path.name])
        self.assertEqual(rec.snapshot()[1], '')

    def test_error_path_still_saves(self):
        FakeEngine.script = [[event('commit', 'a b')], RuntimeError('boom')]
        store = self.store(interval=3600)
        rec = record(store)
        self.assertEqual((rec.state, rec.error), ('Error', 'boom'))
        self.assertEqual(store.read().decode('utf-8'), '1\n00:00:01,000 --> 00:00:01,950\na b\n\n')

    def test_no_committed_words_no_file(self):
        FakeEngine.script = [[{'type': 'partial', 'open': [{'text': 'x', 'start': 0, 'end': 1}], 'tail': []}]]
        store = self.store(interval=3600)
        rec = record(store)
        self.assertEqual(rec.state, 'Stopped')
        self.assertIsNone(store.read())
        self.assertEqual(self.files(), [])

    def test_periodic_save_during_recording(self):
        clock, written = [0.0], []
        store = self.store(interval=5.0, now=lambda: clock[0])
        real = store.update
        store.update = lambda words, force=False: written.append(force) or real(words, force)
        FakeEngine.script = [[event('commit', 'a')], [event('commit', 'b', 2.0)], [event('commit', 'c', 3.0)], lambda: clock.__setitem__(0, 9.0) or [], [event('commit', 'd', 4.0)]]
        FakeEngine.finish_events = []
        record(store)
        # a: first subtitle written at once; b, c: held back by the 5 s interval; once the clock has passed it the
        # unchanged words are written; d is held back again (the clock stands still) and saved by the final pass
        self.assertEqual(written, [False, False, False, False, False, True])
        self.assertEqual(store.read().decode('utf-8').count(' --> '), 2)

    def test_words_deferred_by_the_interval_are_saved_at_the_end(self):
        # finish() delivers nothing new here; the words committed since the last periodic write must still land in
        # the file when the recorder stops
        FakeEngine.script = [[event('commit', 'سلام دنیا')], [event('commit', 'خوبی', 3.0)], [event('commit', 'بله', 4.0)]]
        FakeEngine.finish_events = []
        store = self.store(interval=3600)
        rec = record(store)
        self.assertEqual(rec.state, 'Stopped')
        self.assertEqual(rec.snapshot()[0], 'سلام دنیا خوبی بله')
        self.assertEqual(store.read().decode('utf-8'), '1\n00:00:01,000 --> 00:00:01,950\nسلام دنیا\n\n2\n00:00:03,000 --> 00:00:04,450\nخوبی بله\n\n')


if __name__ == '__main__':
    unittest.main()
