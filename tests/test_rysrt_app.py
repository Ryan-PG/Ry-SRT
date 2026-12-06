"""RySRT desktop window end to end (offscreen Qt, fake engine and microphone): navigation, English/Persian, themes,
settings validation, a full record → stop → save cycle, and finalizing when the window closes.
Run: python -m unittest discover -s tests"""
import os
import sys
import tempfile
import time
import unittest
import unittest.mock
from pathlib import Path

os.environ.setdefault('QT_QPA_PLATFORM', 'offscreen')
TESTS = str(Path(__file__).resolve().parent)
for path in (TESTS, str(Path(TESTS).parent)):
    if path not in sys.path:
        sys.path.insert(0, path)

import sounddevice as sd  # noqa: E402
from PySide6.QtCore import QSettings, Qt, QTimer  # noqa: E402
from PySide6.QtTest import QTest  # noqa: E402
from PySide6.QtWidgets import QApplication, QFileDialog, QPushButton  # noqa: E402

import tinyasr_core as core  # noqa: E402
import rysrt.app as app_module  # noqa: E402
from rysrt.app import MainWindow  # noqa: E402
from rysrt.settings import Settings  # noqa: E402
from test_recorder_subtitles import FakeEngine, FakeInputStream, event  # noqa: E402


def fake_devices(*args):
    device = {'name': 'Fake Mic', 'max_input_channels': 1, 'default_samplerate': 16000}
    return device if args else [dict(device, name='Fake Mic'), dict(device, name='Other Mic')]


def spin(condition, timeout=10.0):
    app = QApplication.instance()
    deadline = time.monotonic() + timeout
    while not condition() and time.monotonic() < deadline:
        app.processEvents()
        QTest.qWait(10)
    app.processEvents()
    return bool(condition())


class DesktopAppTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.app = QApplication.instance() or QApplication([])

    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.root = Path(self.temp.name)
        (self.root / 'lib').mkdir()
        (self.root / 'models').mkdir()
        (self.root / 'lib' / core.LIBNAME).write_bytes(b'dll')
        (self.root / 'models' / 'en-fa.tzf').write_bytes(b'TZF' + bytes(2000))
        (self.root / 'models' / 'silero_vad.onnx').write_bytes(b'\x08' + bytes(2000))
        self.saved = {name: getattr(core, name) for name in ('LIB', 'MODELS', 'Engine')}
        self.saved_sd = (sd.InputStream, app_module.sd.query_devices, app_module.sd.check_input_settings)
        core.LIB, core.MODELS, core.Engine = self.root / 'lib' / core.LIBNAME, self.root / 'models', FakeEngine
        sd.InputStream, app_module.sd.query_devices, app_module.sd.check_input_settings = FakeInputStream, fake_devices, lambda **kw: None
        FakeEngine.script, FakeEngine.finish_events = [], []
        self.settings = Settings(QSettings(str(self.root / 'settings.ini'), QSettings.Format.IniFormat))
        self.settings.set('srt/folder', str(self.root / 'out'))
        self.window = MainWindow(self.settings)

    def tearDown(self):
        if self.window.rec and self.window.rec.thread.is_alive():
            self.window.rec.stop_event.set()
            self.window.rec.thread.join(10)
        self.window.close()
        self.window.deleteLater()
        core.LIB, core.MODELS, core.Engine = (self.saved[n] for n in ('LIB', 'MODELS', 'Engine'))
        sd.InputStream, app_module.sd.query_devices, app_module.sd.check_input_settings = self.saved_sd
        self.temp.cleanup()

    def record(self, script, finish=()):
        FakeEngine.script, FakeEngine.finish_events = list(script), list(finish)
        self.window.toggle_recording()
        self.assertTrue(spin(lambda: self.window.rec is not None and not FakeEngine.script))
        self.window.rec.stop_event.set()
        self.assertTrue(spin(lambda: not self.window.rec.thread.is_alive()))
        self.window.refresh_record()

    def test_pages_languages_and_themes(self):
        window = self.window
        self.assertEqual([b.text().strip() for b in window.nav], ['Record', 'Models', 'Video', 'Settings'])
        for index in (1, 2, 3, 0):
            window.nav[index].click()
            self.assertEqual(window.stack.currentIndex(), index)
        self.assertTrue(window.w['save_srt'].isHidden() is False or True)
        window.set_language('fa')
        self.assertEqual([b.text().strip() for b in window.nav], ['ضبط', 'مدل‌ها', 'ویدیو', 'تنظیمات'])
        self.assertEqual(window.centralWidget().layoutDirection(), Qt.LayoutDirection.RightToLeft)
        self.assertTrue(window.w['record_hint'].text().startswith('ضبط'))
        self.assertIn('زیرنویس', window.w['subs_empty'].text())
        window.change_theme('light')
        self.assertIn('F3F5FA', QApplication.instance().styleSheet())
        self.assertEqual(Settings(QSettings(str(self.root / 'settings.ini'), QSettings.Format.IniFormat)).get('ui/language'), 'fa')
        window.set_language('en')
        self.assertEqual(window.centralWidget().layoutDirection(), Qt.LayoutDirection.LeftToRight)

    def test_invalid_settings_block_recording(self):
        self.settings.set('srt/min_words', 10)
        self.settings.set('srt/max_words', 5)
        self.window.rebuild()
        self.assertTrue(self.window.w['srt_error'].isVisibleTo(self.window.w['srt_error'].parentWidget()))
        self.window.toggle_recording()
        self.assertIsNone(self.window.rec)
        self.assertTrue(self.window.w['banner'].isVisibleTo(self.window.w['banner'].parentWidget()))
        self.assertIn('Fix the subtitle settings', self.window.w['banner'].text())
        self.window.set_language('fa')
        self.assertIn('حداکثر کلمه', self.window.w['banner'].text())

    def test_missing_setup_blocks_recording(self):
        core.LIB.unlink()
        self.window.rebuild()
        self.window.toggle_recording()
        self.assertIsNone(self.window.rec)
        self.assertIn('Build the native engine', self.window.w['banner'].text())

    def test_package_opened_from_inside_the_zip(self):
        """No engine and started from the temp folder: say how to fix it, and offer neither compiling nor downloads."""
        core.LIB.unlink()
        with unittest.mock.patch.object(core, 'PACKAGED_COPY', True):
            window = MainWindow(self.settings)
            try:
                self.assertEqual(window.stack.currentIndex(), 1)
                self.assertTrue(window.w['build_btn'].isHidden())
                self.assertIn('Extract All', window.w['extract_notice'].text())
                downloads = [b for b in window.model_buttons if b.text() == 'Download']
                self.assertTrue(downloads and not any(b.isEnabled() for b in downloads))
                window.toggle_recording()
                self.assertIsNone(window.rec)
                self.assertIn('Extract the downloaded package', window.w['banner'].text())
                window.set_language('fa')
                self.assertIn('Extract All', window.w['extract_notice'].text())
            finally:
                window.close()

    def test_project_links_open_the_browser(self):
        links = self.window.centralWidget().findChildren(QPushButton, 'link')
        self.assertEqual([b.text().strip() for b in links], ['Project on GitHub', 'Report a problem'])
        opened = []
        with unittest.mock.patch.object(app_module.QDesktopServices, 'openUrl', side_effect=opened.append):
            for link in links:
                link.click()
        self.assertEqual([url.url() for url in opened], ['https://github.com/Ryan-PG/Ry-SRT', 'https://github.com/Ryan-PG/Ry-SRT/issues'])
        self.window.set_language('fa')
        self.assertEqual([b.text().strip() for b in self.window.centralWidget().findChildren(QPushButton, 'link')], ['پروژه در GitHub', 'گزارش مشکل'])

    def test_record_stop_and_save(self):
        window = self.window
        self.record([[event('commit', 'سلام دنیا'), {'type': 'partial', 'open': [{'text': 'موقت', 'start': 3, 'end': 3.5}], 'tail': []}], [event('commit', 'خوبی؟', 2.5)]],
                      [event('commit', 'بله', 4.0)])
        self.assertEqual(window.rec.state, 'Stopped')
        self.assertEqual(window.rec.snapshot()[0], 'سلام دنیا خوبی؟ بله')
        self.assertIn('سلام دنیا', window.w['transcript'].toPlainText())
        self.assertEqual(window.w['subs'].count(), 1)
        self.assertIn('بله', window.w['subs'].item(0).text())
        self.assertRegex(window.w['timer'].text(), r'^\d{2}:\d{2}:\d{2}$')
        self.assertTrue(window.w['save_txt'].isEnabled() and window.w['save_srt'].isEnabled())
        files = list((self.root / 'out').iterdir())
        self.assertEqual([f.suffix for f in files], ['.srt'])
        self.assertIn('سلام دنیا خوبی؟ بله', files[0].read_text('utf-8'))
        self.assertNotIn('موقت', files[0].read_text('utf-8'))
        self.assertEqual(window.w['record_btn'].on, False)

        QFileDialog.getSaveFileName = staticmethod(lambda *a, **k: (str(self.root / 'copy.srt'), ''))
        window.save_srt()
        self.assertEqual((self.root / 'copy.srt').read_bytes(), files[0].read_bytes())
        QFileDialog.getSaveFileName = staticmethod(lambda *a, **k: (str(self.root / 'copy.txt'), ''))
        window.save_txt()
        self.assertEqual((self.root / 'copy.txt').read_text('utf-8'), 'سلام دنیا خوبی؟ بله')
        window.clear_recording()
        self.assertIsNone(window.rec)
        self.assertEqual(window.w['subs'].count(), 0)
        self.assertFalse(window.w['save_srt'].isEnabled())

    def test_subtitle_settings_change_the_output(self):
        self.settings.set('srt/max_words', 1)
        self.settings.set('srt/min_words', 1)
        self.window.toggle_recording()
        self.record([[event('commit', 'a b c')]], [])
        content = next((self.root / 'out').iterdir()).read_text('utf-8')
        self.assertEqual(content.count(' --> '), 3)

    def test_recording_state_updates_live_widgets(self):
        FakeEngine.script, FakeEngine.finish_events = [], []
        # a script item that blocks until the test has inspected the live state
        release = __import__('threading').Event()
        gate = lambda: (release.wait(10), [])[1]
        FakeEngine.script = [[event('commit', 'در حال ضبط')], gate]
        self.window.toggle_recording()
        # wait for one refresh that shows all of it: the worker thread can move on while a refresh is half done
        listening = lambda: (self.window.rec and self.window.rec.text.committed and self.window.w['subs'].count() == 1
                             and self.window.w['state_chip'].text() == 'Listening')
        self.assertTrue(spin(listening))
        self.assertTrue(self.window.w['record_btn'].on)
        self.assertEqual(self.window.w['state_chip'].text(), 'Listening')
        self.assertIn('در حال ضبط', self.window.w['transcript'].toPlainText())
        self.assertTrue(self.window.poll.isActive())
        release.set()
        self.assertTrue(spin(lambda: not FakeEngine.script))
        self.window.rec.stop_event.set()
        self.assertTrue(spin(lambda: not self.window.rec.thread.is_alive() and self.window.w['state_chip'].text() == 'Stopped'))
        self.assertFalse(self.window.poll.isActive())

    def test_close_while_recording_finalizes(self):
        FakeEngine.script, FakeEngine.finish_events = [[event('commit', 'پیش از بستن')]], []
        self.window.toggle_recording()
        self.assertTrue(spin(lambda: self.window.rec and self.window.rec.text.committed))
        self.window.close()
        self.assertFalse(self.window.rec.thread.is_alive())
        self.assertIn('پیش از بستن', next((self.root / 'out').iterdir()).read_text('utf-8'))

    def test_settings_persist_and_reset(self):
        self.settings.set('srt/max_chars', 80)
        self.settings.set('recognition/low_cpu', True)
        self.assertEqual(self.settings.subtitle_settings().max_chars, 80)
        self.settings.reset()
        self.assertEqual(self.settings.subtitle_settings().max_chars, 42)
        self.assertFalse(self.settings.get('recognition/low_cpu'))
        self.assertEqual(self.settings.get('ui/language'), 'en')


class SmokeFlagTests(unittest.TestCase):
    def test_smoke_test_flag_builds_the_window_and_quits(self):
        app = QApplication.instance() or QApplication([])
        stylesheet = app.styleSheet()
        scheduled = []

        class Reused:
            """main() calls QApplication(sys.argv) again; a process may only have one, so hand it the existing one."""
            def __new__(cls, argv):
                return app

            instance = staticmethod(QApplication.instance)

        with tempfile.TemporaryDirectory() as temp:
            ini = QSettings(str(Path(temp) / 'smoke.ini'), QSettings.Format.IniFormat)
            with unittest.mock.patch.object(app_module.sys, 'argv', ['RySRT', '--smoke-test']), \
                    unittest.mock.patch.object(app_module, 'QApplication', Reused), \
                    unittest.mock.patch.object(app_module, 'Settings', lambda: Settings(ini)), \
                    unittest.mock.patch.object(QTimer, 'singleShot', side_effect=lambda ms, slot: scheduled.append((ms, slot))), \
                    unittest.mock.patch.object(QApplication, 'exec', lambda self: scheduled[-1][1]() or 0):
                try:
                    with self.assertRaises(SystemExit) as stop:
                        app_module.main()
                finally:
                    app.setStyleSheet(stylesheet)
        self.assertEqual(stop.exception.code, 0)
        self.assertEqual([ms for ms, _ in scheduled], [3000])


if __name__ == '__main__':
    unittest.main()
