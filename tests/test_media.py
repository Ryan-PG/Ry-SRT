"""Video and audio file transcription (no microphone, no native engine needed): ffmpeg decoding, the whole-file pass,
incremental writing next to the file, cancellation and the desktop page that drives them.
Run: python -m unittest discover -s tests"""
import os
import sys
import tempfile
import threading
import time
import unittest
from pathlib import Path
from types import SimpleNamespace

TESTS = str(Path(__file__).resolve().parent)
for path in (TESTS, str(Path(TESTS).parent)):
    if path not in sys.path:
        sys.path.insert(0, path)

import numpy as np

import tinyasr_core as core
from media_transcribe import decode_audio, duration_label, find_ffmpeg, transcribe_media
from subtitle_srt import SrtStore, SubtitleSettings

FFMPEG = find_ffmpeg()


def words(text, first=0.5, step=0.6):
    return [{'text': t, 'start': first + i * step, 'end': first + (i + 1) * step - 0.05} for i, t in enumerate(text.split())]


class FakeFileEngine:
    pieces, opened, closed, seen = [], 0, 0, []
    fail = False

    def __init__(self, path=None, threads=1):
        FakeFileEngine.opened += 1

    def transcribe(self, audio, language, beam, progress=None, cancelled=None):
        FakeFileEngine.seen.append((len(audio), language, beam))
        for i, piece in enumerate(FakeFileEngine.pieces):
            if FakeFileEngine.fail:
                raise RuntimeError('engine exploded')
            yield piece
            if progress:
                progress((i + 1) / len(FakeFileEngine.pieces))
            if cancelled and cancelled():
                return False
        return True

    def close(self):
        FakeFileEngine.closed += 1


class TranscribeTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.folder = Path(self.temp.name)
        self.media = self.folder / 'clips'
        self.media.mkdir()
        FakeFileEngine.pieces, FakeFileEngine.opened, FakeFileEngine.closed, FakeFileEngine.seen, FakeFileEngine.fail = [], 0, 0, [], False

    def tearDown(self):
        self.temp.cleanup()

    def run_job(self, name='clip.mp4', **kwargs):
        path = self.media / name
        path.write_bytes(b'not really a video')
        audio = np.zeros(16000 * 10, dtype=np.float32)
        return path, transcribe_media(path, kwargs.pop('directory', self.media), SubtitleSettings(min_words=1, max_words=2),
                                      FakeFileEngine, 'fa', 4, **kwargs) if self.patch_decode(audio) else None

    def patch_decode(self, audio):
        import media_transcribe
        original = media_transcribe.decode_audio
        media_transcribe.decode_audio = lambda path, ffmpeg: audio
        self.addCleanup(setattr, media_transcribe, 'decode_audio', original)
        return True

    def test_writes_srt_and_txt_next_to_the_file(self):
        FakeFileEngine.pieces = [words('سلام دنیا'), words('این یک آزمون است', first=9)]
        path, result = self.run_job()
        self.assertEqual(FakeFileEngine.seen, [(16000 * 10, 'fa', 4)])
        self.assertEqual((result['complete'], result['count'], FakeFileEngine.closed), (True, 3, 1))
        self.assertEqual(sorted(p.name for p in self.media.iterdir()), ['clip.mp4', 'clip.srt', 'clip.txt'])
        self.assertIn('سلام دنیا', (self.media / 'clip.srt').read_text('utf-8'))
        self.assertIn('این یک آزمون است', (self.media / 'clip.txt').read_text('utf-8'))
        self.assertEqual(result['text'], 'سلام دنیا این یک آزمون است')

    def test_never_overwrites_an_existing_subtitle_file(self):
        (self.media / 'clip.srt').write_text('old', encoding='utf-8')
        (self.media / 'clip.txt').write_text('old', encoding='utf-8')
        FakeFileEngine.pieces = [words('a b')]
        path, result = self.run_job()
        self.assertEqual(result['store'].path.name, 'clip_1.srt')
        self.assertEqual((self.media / 'clip.srt').read_text('utf-8'), 'old')
        self.assertTrue((self.media / 'clip_1.txt').exists())

    def test_subtitles_are_written_while_the_file_is_read(self):
        FakeFileEngine.pieces = [words('a b'), words('c d', first=9)]
        path = self.media / 'x.wav'
        path.write_bytes(b'x')
        self.patch_decode(np.zeros(32000, dtype=np.float32))
        stores, reports = [], []
        result = transcribe_media(path, self.media, SubtitleSettings(min_words=1, max_words=2), FakeFileEngine, 'fa', 1,
                                  progress=lambda f, d, t: reports.append((round(f, 1), d, t)),
                                  on_store=stores.append)
        self.assertEqual(len(stores), 1)
        self.assertEqual(reports, [(0.5, 1.0, 2.0), (1.0, 2.0, 2.0)])
        self.assertEqual(stores[0].read().decode('utf-8').count(' --> '), 2)

    def test_cancel_keeps_what_was_found(self):
        FakeFileEngine.pieces = [words('a b'), words('c d', first=9), words('e f', first=19)]
        flags = iter([False, True, True])
        path, result = self.run_job('song.mp3', cancelled=lambda: next(flags))
        self.assertEqual(result['complete'], False)
        self.assertEqual(result['text'], 'a b c d')
        self.assertNotIn('e f', (self.media / 'song.srt').read_text('utf-8'))
        self.assertEqual(FakeFileEngine.closed, 1)

    def test_silent_file_writes_nothing(self):
        FakeFileEngine.pieces = [[]]
        path, result = self.run_job()
        self.assertEqual((result['count'], result['text']), (0, ''))
        self.assertEqual([p.name for p in self.media.iterdir()], ['clip.mp4'])

    def test_engine_failure_closes_the_engine_and_writes_found_words(self):
        FakeFileEngine.pieces = [words('a b')]
        original = FakeFileEngine.transcribe

        def failing(self_, audio, language, beam, progress=None, cancelled=None):
            yield words('a b')
            raise RuntimeError('engine exploded')

        FakeFileEngine.transcribe = failing
        self.addCleanup(setattr, FakeFileEngine, 'transcribe', original)
        with self.assertRaisesRegex(RuntimeError, 'exploded'):
            self.run_job()
        self.assertEqual(FakeFileEngine.closed, 1)
        self.assertIn('a b', (self.media / 'clip.srt').read_text('utf-8'))

    def test_labels(self):
        self.assertEqual((duration_label(0), duration_label(59), duration_label(125), duration_label(3723)), ('0:00', '0:59', '2:05', '1:02:03'))


@unittest.skipUnless(FFMPEG, 'ffmpeg is not available')
class DecodeTests(unittest.TestCase):
    def test_decodes_to_16_khz_mono(self):
        with tempfile.TemporaryDirectory() as temp:
            media = Path(temp)
            source = media / 'tone.wav'
            subprocess_run([FFMPEG, '-v', 'error', '-f', 'lavfi', '-i', 'sine=frequency=440:duration=3', '-ac', '2', '-ar', '44100', str(source)])
            audio = decode_audio(source, FFMPEG)
            self.assertEqual((audio.dtype, len(audio)), (np.float32, 48000))
            self.assertGreater(float(np.abs(audio).max()), 0.05)
            with self.assertRaises(RuntimeError):
                decode_audio(media / 'missing.mp4', FFMPEG)


def subprocess_run(args):
    import subprocess
    subprocess.run(args, check=True, capture_output=True)


class VideoPageTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        os.environ.setdefault('QT_QPA_PLATFORM', 'offscreen')
        from PySide6.QtWidgets import QApplication
        cls.app = QApplication.instance() or QApplication([])

    def setUp(self):
        from PySide6.QtCore import QSettings
        from rysrt.app import MainWindow
        from rysrt.settings import Settings
        self.temp = tempfile.TemporaryDirectory()
        self.root = Path(self.temp.name)
        (self.root / 'lib').mkdir()
        (self.root / 'models').mkdir()
        (self.root / 'lib' / core.LIBNAME).write_bytes(b'dll')
        (self.root / 'models' / 'en-fa.tzf').write_bytes(b'TZF' + bytes(2000))
        (self.root / 'models' / 'silero_vad.onnx').write_bytes(b'\x08' + bytes(2000))
        self.saved = {n: getattr(core, n) for n in ('LIB', 'MODELS', 'Engine')}
        core.LIB, core.MODELS, core.Engine = self.root / 'lib' / core.LIBNAME, self.root / 'models', FakeFileEngine
        FakeFileEngine.pieces, FakeFileEngine.fail = [words('اولین زیرنویس'), words('دومی', first=12)], False
        self.media = self.root / 'media'
        self.media.mkdir()
        (self.media / 'movie.mkv').write_bytes(b'video')
        import media_transcribe
        self.decode = media_transcribe.decode_audio
        media_transcribe.decode_audio = lambda path, ffmpeg: np.zeros(16000 * 20, dtype=np.float32)
        self.window = MainWindow(Settings(QSettings(str(self.root / 'settings.ini'), QSettings.Format.IniFormat)))

    def tearDown(self):
        self.window.close()
        import media_transcribe
        media_transcribe.decode_audio = self.decode
        core.LIB, core.MODELS, core.Engine = (self.saved[n] for n in ('LIB', 'MODELS', 'Engine'))
        self.temp.cleanup()

    def spin(self, condition, timeout=10):
        from PySide6.QtTest import QTest
        deadline = time.monotonic() + timeout
        while not condition() and time.monotonic() < deadline:
            self.app.processEvents()
            QTest.qWait(10)
        self.app.processEvents()
        return bool(condition())

    def test_page_transcribes_and_shows_result(self):
        window = self.window
        self.assertEqual(window.nav[2].text().strip(), 'Video')
        window.start_video(self.media / 'movie.mkv')
        self.assertTrue(self.spin(lambda: window.file_job is None))
        result = window.last_file['result']
        self.assertEqual((result['complete'], result['count']), (True, 2))
        self.assertEqual(window.w['video_cues'].count(), 2)
        self.assertIn('movie.srt', window.w['video_result'].text())
        self.assertEqual(sorted(p.name for p in self.media.iterdir()), ['movie.mkv', 'movie.srt', 'movie.txt'])
        self.assertTrue(window.w['video_save'].isEnabled())
        window.set_language('fa')
        self.assertEqual(window.nav[2].text().strip(), 'ویدیو')
        self.assertIn('ذخیره شد', window.w['video_result'].text())

    def test_cancel_and_missing_setup(self):
        window = self.window
        flags = threading.Event()
        FakeFileEngine.pieces = [words('یک دو'), words('سه چهار', first=30), words('پنج', first=60)]

        class Slow(FakeFileEngine):
            def transcribe(self_, *args, **kwargs):
                flags.wait(5)
                return FakeFileEngine.transcribe(self_, *args, **kwargs)

        core.Engine = Slow
        window.start_video(self.media / 'movie.mkv')
        self.assertIsNotNone(window.file_job)
        window.cancel_video()
        flags.set()
        self.assertTrue(self.spin(lambda: window.file_job is None))
        self.assertFalse(window.last_file['result']['complete'])
        self.assertIn('Cancelled', window.w['video_result'].text())
        core.LIB.unlink()
        window.start_video(self.media / 'movie.mkv')
        self.assertIsNone(window.file_job)
        self.assertIn('Build the native engine', window.w['video_banner'].text())
        self.assertTrue(window.w['video_banner'].isVisibleTo(window.w['video_banner'].parentWidget()))


if __name__ == '__main__':
    unittest.main()
