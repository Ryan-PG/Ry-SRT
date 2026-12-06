"""Development helper: renders every RySRT page to PNG so the layout can be reviewed without opening the app.
Usage: python tools/screenshot.py [output folder]
"""
import sys
import tempfile
from pathlib import Path

from PySide6.QtCore import QSettings, Qt
from PySide6.QtTest import QTest
from PySide6.QtWidgets import QApplication

PROJECT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(PROJECT))

from rysrt.app import MainWindow  # noqa: E402
from rysrt.settings import Settings  # noqa: E402


def main():
    app = QApplication(sys.argv)
    app.setStyle('Fusion')
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(tempfile.mkdtemp())
    out.mkdir(parents=True, exist_ok=True)
    window = MainWindow(Settings(QSettings(str(out / 'settings.ini'), QSettings.Format.IniFormat)))
    for theme, language in (('dark', 'en'), ('light', 'en'), ('dark', 'fa')):
        window.change_theme(theme) if window.theme_name != theme else None
        window.set_language(language)
        for index, name in enumerate(('record', 'models', 'video', 'settings')):
            window.show_page(index)
            QTest.qWait(80)
            window.grab().save(str(out / f'{name}-{theme}-{language}.png'))
    window.rec = None
    window.close()
    print(out)


if __name__ == '__main__':
    main()
