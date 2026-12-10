"""RySRT main window: Record, Models and Settings pages over the shared tinyasr core."""
import html
import sys
import threading
import time
from pathlib import Path

import sounddevice as sd
from PySide6.QtCore import QLocale, QSize, Qt, QTimer, QUrl
from PySide6.QtGui import (QBrush, QColor, QDesktopServices, QPixmap, QFont, QFontDatabase, QIcon, QKeySequence, QShortcut, QTextCharFormat,
                           QTextCursor)
from PySide6.QtWidgets import (QApplication, QCheckBox, QComboBox, QDoubleSpinBox, QFileDialog, QFrame, QGridLayout,
                               QHBoxLayout, QLabel, QLineEdit, QListWidget, QListWidgetItem, QMainWindow, QMessageBox,
                               QPlainTextEdit, QProgressBar, QPushButton, QScrollArea, QSpinBox, QSplitter,
                               QStackedWidget, QSizePolicy, QTextEdit, QVBoxLayout, QWidget)

import tinyasr_core as core
from subtitle_srt import SrtStore, build_subtitles, format_timestamp, validate_settings
from . import __version__
from .i18n import ERRORS_FA, is_rtl, translate
from .settings import AUTO_LANGUAGE, Settings
from .theme import PALETTES, stylesheet
from .widgets import Card, LevelMeter, RecordButton, fill_cues
from .workers import Worker
from .video import VideoPageMixin

ASSETS = Path(__file__).resolve().parents[1] / 'assets'
PROJECT = core.BASE_DIR
PROJECT_URL = 'https://github.com/Ryan-PG/Ry-SRT'
PAGES = ('record', 'models', 'video', 'settings')
STATE_STYLE = {'Loading model': ('state_loading', 'busy'), 'Listening': ('state_listening', 'live'),
               'Finalizing': ('state_finalizing', 'busy'), 'Stopped': ('state_stopped', 'ok'), 'Error': ('state_error', 'error')}
SUBTITLE_FIELDS = (('srt/min_words', 'min_words', 1, 50, 1), ('srt/max_words', 'max_words', 1, 50, 1),
                   ('srt/max_duration', 'max_duration', 0.5, 60.0, 0.5), ('srt/max_chars', 'max_chars', 8, 200, 1),
                   ('srt/max_lines', 'max_lines', 1, 4, 1), ('srt/pause_gap', 'pause_gap', 0.0, 10.0, 0.1),
                   ('srt/save_interval', 'save_interval', 1, 120, 1))


def read_languages(progress, path):
    engine = core.Engine(path, 1)
    try:
        return engine.languages
    finally:
        engine.close()


def download_job(progress, name):
    core.fetch_model(name + '.tzf', progress)
    core.fetch_model('silero_vad.onnx', progress)


class MainWindow(VideoPageMixin, QMainWindow):
    def __init__(self, settings):
        super().__init__()
        self.settings = settings
        self.language = settings.get('ui/language') if settings.get('ui/language') in ('en', 'fa') else 'en'
        self.theme_name = settings.get('ui/theme') if settings.get('ui/theme') in ('dark', 'light') else 'dark'
        # a package opened from inside the zip opens on Models, where it says why nothing works yet
        self.page_index = 1 if core.PACKAGED_COPY else 0
        self.rec = None
        self.workers = []
        self.lang_codes = {}
        self.loading_languages = None
        self.job = None  # the running Models job; kept as last_job once finished
        self.last_job = None
        self.file_job, self.last_file, self.file_error = None, None, None
        self.file_cancel = threading.Event()
        self.model_buttons = []
        self.w = {}
        self.last_text = self.sub_signature = None
        self.banner = ('', False, None)
        self.setWindowTitle('RySRT')
        self.setWindowIcon(QIcon(str(ASSETS / 'logo.png')))
        self.setMinimumSize(1000, 680)
        self.resize(1300, 840)
        self.poll = QTimer(self, interval=120, timeout=self.refresh_record)
        self.heartbeat = QTimer(self, interval=5000, timeout=self.ping)
        QShortcut(QKeySequence('Ctrl+R'), self, activated=self.toggle_recording)
        QApplication.instance().setStyleSheet(stylesheet(self.theme_name))
        self.rebuild()
        self.statusBar().showMessage(self.t('about', version=__version__))
        self.load_languages()

    # ---------- helpers ----------
    def t(self, key, **fields):
        return translate(self.language, key, **fields)

    @property
    def p(self):
        return PALETTES[self.theme_name]

    def icon(self, name):
        return QIcon(str(ASSETS / 'icons' / f'{name}-{self.theme_name}.png'))

    def notify(self, message):
        self.statusBar().showMessage(message, 8000)

    def localized_errors(self):
        errors = validate_settings(self.settings.subtitle_settings(), float(self.settings.get('srt/save_interval')))
        return [ERRORS_FA.get(e, e) for e in errors] if self.language == 'fa' else errors

    def srt_folder(self):
        text = self.settings.get('srt/folder')
        if not text:
            return core.ROOT / 'subtitles'
        path = Path(text).expanduser()
        return path if path.is_absolute() else PROJECT / path

    def input_devices(self):
        return {d['name']: i for i, d in enumerate(sd.query_devices()) if d['max_input_channels'] > 0}

    def model_path(self, model=None):
        return core.model_path((model or self.settings.get('recognition/model')) + '.tzf')

    def model_ready(self):
        return core.valid_model(self.model_path()) and core.valid_model(core.model_path('silero_vad.onnx'))

    # ---------- structure ----------
    def rebuild(self):
        """Recreate every page (after a language or theme change); live state is read back from self."""
        self.w = {}
        self.model_buttons = []
        self.last_text = self.sub_signature = None
        old = self.takeCentralWidget()
        if old:
            old.deleteLater()
        self.build_ui()
        self.restore_banner()
        self.refresh_record()
        self.render_video()
        self.render_job()

    def set_language(self, language):
        if language == self.language:
            return
        self.language = language
        self.settings.set('ui/language', language)
        self.rebuild()

    def change_theme(self, name):
        if name == self.theme_name:
            return
        self.theme_name = name
        self.settings.set('ui/theme', name)
        QApplication.instance().setStyleSheet(stylesheet(name))
        self.rebuild()

    def build_ui(self):
        root = QFrame()
        root.setObjectName('root')
        layout = QHBoxLayout(root)
        layout.setContentsMargins(0, 0, 0, 0)
        layout.setSpacing(0)
        root.setLayoutDirection(Qt.LayoutDirection.RightToLeft if self.language == 'fa' else Qt.LayoutDirection.LeftToRight)

        rail = QFrame()
        rail.setObjectName('rail')
        rail.setFixedWidth(236)
        side = QVBoxLayout(rail)
        side.setContentsMargins(16, 22, 16, 18)
        side.setSpacing(4)
        brand = QHBoxLayout()
        mark = QLabel()
        mark.setPixmap(QPixmap(str(ASSETS / 'logo.png')).scaled(48, 48, Qt.AspectRatioMode.KeepAspectRatio,
                                                                 Qt.TransformationMode.SmoothTransformation))
        names = QVBoxLayout()
        names.setSpacing(0)
        title = QLabel('RySRT')
        title.setObjectName('brand')
        sub = QLabel(self.t('app_tagline'))
        sub.setObjectName('brand_sub')
        names.addWidget(title)
        names.addWidget(sub)
        brand.addWidget(mark)
        brand.addSpacing(10)
        brand.addLayout(names)
        side.addLayout(brand)
        side.addSpacing(26)
        self.nav = []
        for index, page in enumerate(PAGES):
            button = QPushButton('  ' + self.t('nav_' + page))
            button.setObjectName('nav')
            button.setIcon(self.icon(page))
            button.setIconSize(QSize(20, 20))
            button.setCheckable(True)
            button.setCursor(Qt.CursorShape.PointingHandCursor)
            button.clicked.connect(lambda _=False, i=index: self.show_page(i))
            self.nav.append(button)
            side.addWidget(button)
        side.addStretch(1)
        about = QLabel(self.t('about', version=__version__))
        about.setObjectName('muted')
        about.setWordWrap(True)
        side.addWidget(about)
        side.addSpacing(10)
        # the project: source code, other releases, problem reports
        for text, url in ((self.t('btn_project'), PROJECT_URL), (self.t('btn_issues'), PROJECT_URL + '/issues')):
            link = QPushButton('  ' + text)
            link.setObjectName('link')
            link.setIcon(self.icon('github'))
            link.setIconSize(QSize(18, 18))
            link.setCursor(Qt.CursorShape.PointingHandCursor)
            link.clicked.connect(lambda _=False, u=url: QDesktopServices.openUrl(QUrl(u)))
            side.addWidget(link)

        self.stack = QStackedWidget()
        for builder in (self.record_page, self.models_page, self.video_page, self.settings_page):
            self.stack.addWidget(builder())
        layout.addWidget(rail)
        layout.addWidget(self.stack, 1)
        self.setCentralWidget(root)
        self.show_page(self.page_index)

    def show_page(self, index):
        self.page_index = index
        self.stack.setCurrentIndex(index)
        for i, button in enumerate(self.nav):
            button.setChecked(i == index)

    def heading(self, text, hint=None):
        row = QHBoxLayout()
        row.setSpacing(12)
        title = QLabel(text)
        title.setObjectName('h2')
        row.addWidget(title)
        if hint:
            label = QLabel(hint)
            label.setObjectName('muted')
            label.setWordWrap(True)
            row.addWidget(label, 1, Qt.AlignmentFlag.AlignVCenter)
        return row

    def scrolled(self, page):
        scroll = QScrollArea()
        scroll.setWidgetResizable(True)
        scroll.setFrameShape(QFrame.Shape.NoFrame)
        scroll.setHorizontalScrollBarPolicy(Qt.ScrollBarPolicy.ScrollBarAlwaysOff)
        scroll.setWidget(page)
        return scroll

    def form(self, card):
        grid = QGridLayout()
        grid.setHorizontalSpacing(20)
        grid.setVerticalSpacing(12)
        grid.setColumnStretch(1, 1)
        card.box.addLayout(grid)
        return grid

    def row(self, grid, index, text, *widgets, hint=None, width=520):
        """Label in the first column; fields sit next to it (right in right-to-left layouts) with an optional note."""
        grid.addWidget(QLabel(text), index, 0, Qt.AlignmentFlag.AlignLeading | Qt.AlignmentFlag.AlignVCenter)
        if width:
            for widget in widgets:
                widget.setMaximumWidth(width)
        cell = QWidget()
        cell.setObjectName('cell')
        box = QVBoxLayout(cell)
        box.setContentsMargins(0, 0, 0, 0)
        box.setSpacing(4)
        line = QHBoxLayout()
        line.setSpacing(10)
        for widget in widgets:
            line.addWidget(widget, 0, Qt.AlignmentFlag.AlignVCenter)
        line.addStretch(1)
        box.addLayout(line)
        if hint:
            note = QLabel(hint)
            note.setObjectName('muted')
            note.setWordWrap(True)
            note.setAlignment(Qt.AlignmentFlag.AlignLeading | Qt.AlignmentFlag.AlignVCenter)
            box.addWidget(note)
        grid.addWidget(cell, index, 1)

    def combo(self):
        box = QComboBox()
        box.setSizeAdjustPolicy(QComboBox.SizeAdjustPolicy.AdjustToContents)
        box.setMinimumContentsLength(18)
        return box

    # ---------- Record page ----------
    def record_page(self):
        w = self.w
        page = QWidget()
        layout = QVBoxLayout(page)
        layout.setContentsMargins(28, 22, 28, 22)
        layout.setSpacing(14)

        head = QHBoxLayout()
        head.setSpacing(14)
        title = QLabel(self.t('nav_record'))
        title.setObjectName('h1')
        head.addWidget(title)
        w['state_chip'] = QLabel()
        w['state_chip'].setObjectName('chip')
        head.addWidget(w['state_chip'])
        head.addStretch(1)
        w['rtf'] = QLabel()
        w['rtf'].setObjectName('muted')
        head.addWidget(w['rtf'])
        w['timer'] = QLabel('00:00:00')
        w['timer'].setObjectName('timer')
        head.addWidget(w['timer'])
        layout.addLayout(head)

        w['banner'] = QLabel()
        w['banner'].setWordWrap(True)
        w['banner'].hide()
        layout.addWidget(w['banner'])

        split = QSplitter(Qt.Orientation.Horizontal)
        left = Card()
        left.box.addLayout(self.heading(self.t('transcript_title'), self.t('transcript_hint')))
        w['meter'] = LevelMeter(self.p['accent'], self.p['cyan'], self.p['border'])
        left.box.addWidget(w['meter'])
        w['transcript'] = QTextEdit()
        w['transcript'].setObjectName('transcript')
        w['transcript'].setReadOnly(True)
        w['transcript'].setMinimumHeight(220)
        left.box.addWidget(w['transcript'], 1)
        right = Card()
        right.box.addLayout(self.heading(self.t('subtitles_title')))
        w['subs_empty'] = QLabel(self.t('subtitles_empty'))
        w['subs_empty'].setObjectName('muted')
        w['subs_empty'].setWordWrap(True)
        right.box.addWidget(w['subs_empty'])
        w['subs'] = QListWidget()
        w['subs'].setWordWrap(True)
        w['subs'].setSelectionMode(QListWidget.SelectionMode.NoSelection)
        right.box.addWidget(w['subs'], 1)
        split.addWidget(left)
        split.addWidget(right)
        split.setSizes([680, 520])
        split.setChildrenCollapsible(False)
        layout.addWidget(split, 1)

        bottom = QHBoxLayout()
        bottom.setSpacing(16)
        w['record_btn'] = RecordButton(self.p['danger'], self.p['danger_hover'], self.p['surface'])
        w['record_btn'].clicked.connect(self.toggle_recording)
        bottom.addWidget(w['record_btn'], 0, Qt.AlignmentFlag.AlignVCenter)
        text = QVBoxLayout()
        text.setSpacing(2)
        w['record_hint'] = QLabel()
        w['record_hint'].setObjectName('body')
        w['srt_path'] = QLabel()
        w['srt_path'].setObjectName('muted')
        text.addWidget(w['record_hint'])
        text.addWidget(w['srt_path'])
        bottom.addLayout(text)
        bottom.addStretch(1)
        w['save_txt'] = QPushButton(self.t('btn_save_txt'))
        w['save_txt'].clicked.connect(self.save_txt)
        w['save_srt'] = QPushButton(self.t('btn_save_srt'))
        w['save_srt'].clicked.connect(self.save_srt)
        w['open_folder'] = QPushButton(self.t('btn_open_folder'))
        w['open_folder'].clicked.connect(self.open_folder)
        w['clear'] = QPushButton(self.t('btn_clear'))
        w['clear'].setObjectName('ghost')
        w['clear'].clicked.connect(self.clear_recording)
        for key in ('save_txt', 'save_srt', 'open_folder', 'clear'):
            bottom.addWidget(w[key], 0, Qt.AlignmentFlag.AlignVCenter)
        layout.addLayout(bottom)
        return page

    def blocker(self):
        """Why recording cannot start now, or None."""
        errors = self.localized_errors()
        if errors:
            return self.settings_banner()
        if not core.LIB.is_file() or not self.model_ready():
            return self.t('need_extract' if core.PACKAGED_COPY else 'need_setup')
        return None

    def settings_banner(self):
        errors = self.localized_errors()
        return self.t('bad_settings', errors='؛ '.join(errors) if self.language == 'fa' else '; '.join(errors))

    def toggle_recording(self):
        if self.rec and self.rec.thread.is_alive():
            self.rec.stop_event.set()
            return
        reason = self.blocker()
        if reason:
            self.show_banner(reason, error=True, retranslate=self.settings_banner if self.localized_errors() else None)
            self.show_page(0)
            return
        try:
            devices = self.input_devices()
            device = devices.get(self.settings.get('recognition/device'))
            try:
                device_rate = round(sd.query_devices(device, 'input')['default_samplerate'])
                sd.check_input_settings(device=device, channels=1, samplerate=device_rate, dtype='float32')
            except Exception:
                if device is not None:
                    raise
                # no usable system default is reported: let the recorder open the default input at 16 kHz itself
                device_rate = core.RATE
            srt = SrtStore(self.srt_folder(), self.settings.subtitle_settings(), float(self.settings.get('srt/save_interval')))
            self.rec = core.Recorder(self.model_path(), self.settings.get('recognition/language'), self.settings.get('recognition/threads'),
                                     self.settings.get('recognition/beam'), self.settings.get('recognition/low_cpu'), device, device_rate, srt)
        except Exception as e:
            self.show_banner(self.t('mic_error', error=e), error=True)
            return
        self.show_banner('')
        self.last_text = self.sub_signature = object()
        self.poll.start()
        self.heartbeat.start()
        self.refresh_record()

    def show_banner(self, text, error=False, retranslate=None):
        """Warning line on the Record page; `retranslate` re-words a settings problem after a language change."""
        self.banner = (text, error, retranslate)
        banner = self.w.get('banner')
        if banner:
            banner.setObjectName('banner_error' if error else 'banner')
            banner.setText(text)
            banner.setVisible(bool(text))
            banner.style().unpolish(banner)
            banner.style().polish(banner)

    def restore_banner(self):
        text, error, retranslate = self.banner
        self.show_banner(retranslate() if retranslate else text, error, retranslate)

    def set_transcript(self, final, partial):
        view = self.w['transcript']
        text = final + (' ' if final and partial else '') + partial
        view.setLayoutDirection(Qt.LayoutDirection.RightToLeft if is_rtl(text) else Qt.LayoutDirection.LeftToRight)
        cursor = view.textCursor()
        cursor.beginEditBlock()
        cursor.select(QTextCursor.SelectionType.Document)
        cursor.removeSelectedText()
        if not final and not partial:
            partial = self.t('transcript_placeholder')
        bright, dim = QTextCharFormat(), QTextCharFormat()
        bright.setForeground(QBrush(QColor(self.p['text'])))
        dim.setForeground(QBrush(QColor(self.p['muted'])))
        if final:
            cursor.insertText(final, bright)
        if partial:
            cursor.insertText((' ' if final else '') + partial, dim)
        cursor.endEditBlock()
        bar = view.verticalScrollBar()
        bar.setValue(bar.maximum())

    def refresh_record(self):
        if 'transcript' not in self.w:
            return
        w, r = self.w, self.rec
        alive = bool(r and r.thread.is_alive())
        button = w['record_btn']
        button.set_on(alive)
        button.setToolTip(self.t('btn_stop' if alive else 'btn_record'))
        w['record_hint'].setText(f"{self.t('btn_stop' if alive else 'btn_record')}  ·  {self.t('record_hint')}")
        if not r:
            key, style = 'state_idle', 'idle'
            final = partial = ''
            seconds = processing = 0.0
        else:
            key, style = STATE_STYLE.get(r.state, ('state_idle', 'idle'))
            final, partial, seconds, processing = r.snapshot()
            if r.error:
                self.show_banner(r.error)
        chip = w['state_chip']
        chip.setText(self.t(key))
        chip.setProperty('state', style)
        chip.style().unpolish(chip)
        chip.style().polish(chip)
        w['timer'].setText(time.strftime('%H:%M:%S', time.gmtime(seconds)))
        w['rtf'].setText(self.t('rtf', value=processing / seconds) if seconds else '')
        if r and (final, partial) != self.last_text:
            self.last_text = (final, partial)
            self.set_transcript(final, partial)
        elif not r:
            self.set_transcript('', '')
        subs = r.srt.subtitles if r and r.srt else []
        fill_cues(w['subs'], subs)
        w['subs_empty'].setVisible(not subs)
        if r and r.srt:
            w['srt_path'].setText(self.t('srt_file', path=r.srt.path.name) if r.srt.written else self.t('srt_pending'))
            w['srt_path'].setToolTip(str(r.srt.path))
            if r.srt.error:
                self.show_banner(r.srt.error)
        else:
            w['srt_path'].setText('')
        w['save_txt'].setEnabled(bool(final))
        w['save_srt'].setEnabled(bool(r and r.srt and r.srt.read()))
        w['open_folder'].setEnabled(bool(r and r.srt and r.srt.path.exists()))
        w['clear'].setEnabled(bool(r))
        if alive:
            w['meter'].push(r.level)
        else:
            w['meter'].clear()
            self.poll.stop()
            self.heartbeat.stop()

    def ping(self):
        if self.rec:
            self.rec.heartbeat = time.monotonic()

    def clear_recording(self):
        if self.rec and self.rec.thread.is_alive():
            self.rec.stop_event.set()
            return
        self.rec = None
        self.last_text = self.sub_signature = None
        self.show_banner('')
        self.refresh_record()

    def save_txt(self):
        final = self.rec.snapshot()[0] if self.rec else ''
        if not final:
            self.notify(self.t('nothing_to_save'))
            return
        name = time.strftime('transcript_%Y%m%d_%H%M%S.txt')
        path, _ = QFileDialog.getSaveFileName(self, self.t('btn_save_txt'), name, 'Text (*.txt)')
        if path:
            Path(path).write_text(final, encoding='utf-8')
            self.notify(self.t('saved', path=path))

    def save_srt(self):
        data = self.rec.srt.read() if self.rec and self.rec.srt else None
        if not data:
            self.notify(self.t('no_subtitles'))
            return
        path, _ = QFileDialog.getSaveFileName(self, self.t('btn_save_srt'), str(self.rec.srt.path), 'SubRip (*.srt)')
        if path:
            Path(path).write_bytes(data)
            self.notify(self.t('saved', path=path))

    def open_folder(self):
        folder = self.rec.srt.directory if self.rec and self.rec.srt else self.srt_folder()
        folder.mkdir(parents=True, exist_ok=True)
        QDesktopServices.openUrl(QUrl.fromLocalFile(str(folder)))

    def closeEvent(self, event):
        if self.rec and self.rec.thread.is_alive():
            self.rec.stop_event.set()
            self.rec.thread.join(8)
        event.accept()

    # ---------- Models page ----------
    def models_page(self):
        w = self.w
        page = QWidget()
        layout = QVBoxLayout(page)
        layout.setContentsMargins(28, 22, 28, 22)
        layout.setSpacing(16)

        engine = Card()
        head = QHBoxLayout()
        head.setSpacing(12)
        title = QLabel(self.t('engine_title'))
        title.setObjectName('h2')
        head.addWidget(title)
        w['engine_chip'] = QLabel()
        w['engine_chip'].setObjectName('chip')
        head.addWidget(w['engine_chip'])
        head.addStretch(1)
        w['build_btn'] = QPushButton(self.t('btn_build_engine'))
        w['build_btn'].clicked.connect(self.build_engine)
        head.addWidget(w['build_btn'])
        engine.box.addLayout(head)
        release_engine = core.FROZEN and core.LIB.is_file()
        w['build_btn'].setVisible(not release_engine)
        hint = QLabel(str(core.LIB) if release_engine else self.t('engine_hint') + '\n' + str(core.LIB))
        hint.setObjectName('muted')
        hint.setWordWrap(True)
        hint.setTextInteractionFlags(Qt.TextInteractionFlag.TextSelectableByMouse)
        engine.box.addWidget(hint)
        layout.addWidget(engine)
        # Started from inside the zip: compiling needs Rust, so say what to do instead of offering it
        if core.PACKAGED_COPY:
            w['build_btn'].setVisible(False)
            hint.setVisible(False)
            notice = QLabel(self.t('extract_first'))
            notice.setObjectName('error')
            notice.setWordWrap(True)
            notice.setTextInteractionFlags(Qt.TextInteractionFlag.TextSelectableByMouse)
            w['extract_notice'] = notice
            engine.box.addWidget(notice)

        w['job'] = Card(spacing=8)
        job_row = QHBoxLayout()
        w['job_bar'] = QProgressBar()
        w['job_bar'].setTextVisible(False)
        w['job_text'] = QLabel()
        w['job_text'].setObjectName('body')
        job_row.addWidget(w['job_bar'])
        job_row.addWidget(w['job_text'])
        w['job'].box.addLayout(job_row)
        w['log'] = QPlainTextEdit()
        w['log'].setObjectName('log')
        w['log'].setReadOnly(True)
        w['log'].setMaximumHeight(220)
        w['job'].box.addWidget(w['log'])
        layout.addWidget(w['job'])

        models = Card()
        models.box.addLayout(self.heading(self.t('models_title'), self.t('models_hint')))
        w['model_rows'] = QVBoxLayout()
        w['model_rows'].setSpacing(8)
        models.box.addLayout(w['model_rows'])
        layout.addWidget(models)
        layout.addStretch(1)
        self.refresh_engine()
        self.fill_models()
        return self.scrolled(page)

    def refresh_engine(self):
        if 'engine_chip' not in self.w:
            return
        chip = self.w['engine_chip']
        installed = core.LIB.is_file()
        chip.setText(self.t('engine_installed' if installed else 'engine_missing'))
        chip.setProperty('state', 'ok' if installed else 'error')
        chip.style().unpolish(chip)
        chip.style().polish(chip)

    def fill_models(self):
        rows = self.w['model_rows']
        while rows.count():
            item = rows.takeAt(0)
            if item.widget():
                item.widget().deleteLater()
        self.model_buttons = []
        current = self.settings.get('recognition/model')
        for name, (languages, size) in core.CATALOG.items():
            path = self.model_path(name)
            installed = core.valid_model(path)
            row = QFrame()
            row.setProperty('row', True)
            row.setProperty('current', name == current)
            box = QHBoxLayout(row)
            box.setContentsMargins(18, 12, 14, 12)
            box.setSpacing(16)
            text = QVBoxLayout()
            text.setSpacing(3)
            line = QHBoxLayout()
            line.setSpacing(10)
            label = QLabel(name)
            label.setStyleSheet('font-weight:600;')
            line.addWidget(label)
            if name == current:
                used = QLabel(self.t('model'))
                used.setObjectName('chip')
                used.setProperty('state', 'busy')
                line.addWidget(used)
            line.addStretch(1)
            text.addLayout(line)
            detail = QLabel(languages)
            detail.setObjectName('muted')
            detail.setWordWrap(True)
            text.addWidget(detail)
            size_label = QLabel(self.t('installed_mib', size=path.stat().st_size / 1048576) if installed else f'{size:.1f} MiB')
            size_label.setStyleSheet(f"color:{self.p['success'] if installed else self.p['muted']};font-size:12px;")
            text.addWidget(size_label)
            box.addLayout(text, 1)
            button = QPushButton(self.t('btn_delete' if installed else 'btn_download'))
            button.setObjectName('danger' if installed else 'primary')
            button.clicked.connect(lambda _=False, n=name, i=installed: self.delete_model(n) if i else self.download_model(n))
            # a model downloaded into the temp copy of the executable is deleted with it
            button.setEnabled(not self.job and path.parent == core.MODELS and not (core.PACKAGED_COPY and not installed))
            button.setProperty('locked', core.PACKAGED_COPY and not installed)
            self.model_buttons.append(button)
            box.addWidget(button)
            rows.addWidget(row)

    def start_job(self, kind, fn, *args, model=''):
        if self.job:
            return
        self.job = {'kind': kind, 'model': model, 'fraction': 0.0, 'message': '', 'log': ''}
        worker = Worker(fn, *args, parent=self)
        worker.progress.connect(self.on_progress)
        worker.done.connect(self.on_job_done)
        worker.failed.connect(self.on_job_failed)
        self.workers.append(worker)
        self.render_job()
        worker.start()

    def build_engine(self):
        self.start_job('build', lambda progress: core.build_engine())

    def download_model(self, name):
        self.start_job('download', download_job, name, model=name)

    def delete_model(self, name):
        answer = QMessageBox.question(self, self.t('confirm_title'), self.t('confirm_delete', name=name))
        if answer == QMessageBox.StandardButton.Yes:
            (core.MODELS / (name + '.tzf')).unlink(missing_ok=True)
            self.lang_codes.pop(name, None)
            self.fill_models()

    def on_progress(self, fraction, message):
        if self.job:
            self.job.update(fraction=fraction, message=message)
            self.render_job()

    def on_job_done(self, result):
        if self.job:
            self.job.update(log=(result or '').strip(), outcome='done')
            self.finish_job()

    def on_job_failed(self, message):
        if self.job:
            self.job.update(log=message, outcome='failed')
            self.finish_job()

    def finish_job(self):
        job, self.job = self.job, None
        self.last_job = job
        self.render_job()
        self.refresh_engine()
        self.fill_models()
        self.load_languages()

    def render_job(self):
        if 'job' not in self.w:
            return
        w, job, running = self.w, self.job, bool(self.job)
        w['build_btn'].setEnabled(not running)
        for button in self.model_buttons:
            button.setEnabled(not running and not button.property('locked'))
        if not job:
            job = self.last_job
        w['job'].setVisible(bool(job))
        if not job:
            return
        bar = w['job_bar']
        if running and job['kind'] == 'build':
            bar.setRange(0, 0)
        else:
            bar.setRange(0, 100)
            bar.setValue(0 if job.get('outcome') == 'failed' else 100 if job.get('outcome') else round(job['fraction'] * 100))
        if running:
            text = job['message'] or (self.t('engine_building') if job['kind'] == 'build' else self.t('download_progress', model=job['model'] + '.tzf'))
        elif job.get('outcome') == 'failed':
            text = self.t('job_failed')
        elif job['kind'] == 'build':
            text = self.t('engine_installed')
        else:
            text = self.t('download_done', model=job['model'])
        w['job_text'].setText(text)
        w['log'].setPlainText(job['log'])
        w['log'].setVisible(bool(job['log']))

    def load_languages(self):
        """Read the recognition language codes of the selected model from the model itself."""
        model = self.settings.get('recognition/model')
        if model in self.lang_codes or self.loading_languages or not core.LIB.is_file() or not core.valid_model(self.model_path(model)):
            return
        self.loading_languages = model
        worker = Worker(read_languages, self.model_path(model), parent=self)
        worker.done.connect(lambda codes, m=model: self.languages_ready(m, codes))
        worker.failed.connect(lambda message: self.languages_ready(None, []))
        self.workers.append(worker)
        worker.start()

    def languages_ready(self, model, codes):
        self.loading_languages = None
        if model:
            self.lang_codes[model] = codes
        self.fill_languages()

    def fill_languages(self):
        combo = self.w.get('language')
        if not combo:
            return
        combo.blockSignals(True)
        combo.clear()
        combo.addItem(self.t('auto_language'), AUTO_LANGUAGE)
        for code in self.lang_codes.get(self.settings.get('recognition/model'), []):
            combo.addItem(code, code)
        combo.setCurrentIndex(max(0, combo.findData(self.settings.get('recognition/language'))))
        combo.blockSignals(False)

    # ---------- Settings page ----------
    def settings_page(self):
        w = self.w
        page = QWidget()
        layout = QVBoxLayout(page)
        layout.setContentsMargins(28, 22, 28, 22)
        layout.setSpacing(16)
        title = QLabel(self.t('settings_title'))
        title.setObjectName('h1')
        layout.addWidget(title)
        hint = QLabel(self.t('settings_hint'))
        hint.setObjectName('muted')
        layout.addWidget(hint)

        recognition = Card()
        recognition.box.addWidget(self.section(self.t('recognition')))
        grid = self.form(recognition)
        w['model'] = self.combo()
        for name, (languages, size) in core.CATALOG.items():
            w['model'].addItem(f'{name}  ·  {languages}', name)
        w['model'].setCurrentIndex(max(0, w['model'].findData(self.settings.get('recognition/model'))))
        w['model'].currentIndexChanged.connect(self.model_changed)
        self.row(grid, 0, self.t('model'), w['model'])
        w['language'] = self.combo()
        w['language'].currentIndexChanged.connect(lambda i: self.settings.set('recognition/language', w['language'].itemData(i)))
        self.row(grid, 1, self.t('language'), w['language'])
        self.fill_languages()
        w['mic'] = self.combo()
        refresh = QPushButton(self.t('btn_refresh'))
        refresh.clicked.connect(self.rebuild)
        mic_hint = ''
        try:
            devices = self.input_devices()
            w['mic'].addItem(self.t('system_default'), '')
            for name in devices:
                w['mic'].addItem(name, name)
            if not devices:
                mic_hint = self.t('no_microphones')
            w['mic'].setCurrentIndex(max(0, w['mic'].findData(self.settings.get('recognition/device'))))
            w['mic'].currentIndexChanged.connect(lambda i: self.settings.set('recognition/device', w['mic'].itemData(i)))
        except Exception as e:
            mic_hint = self.t('mic_error', error=e)
        self.row(grid, 2, self.t('microphone'), w['mic'], refresh, hint=mic_hint, width=None)
        w['threads'] = QSpinBox()
        w['threads'].setRange(1, 16)
        w['threads'].setValue(self.settings.get('recognition/threads'))
        w['threads'].valueChanged.connect(lambda v: self.settings.set('recognition/threads', v))
        self.row(grid, 3, self.t('cpu_threads'), w['threads'], width=160)
        w['beam'] = self.combo()
        for label, value in ((self.t('beam_1'), 1), (self.t('beam_4'), 4)):
            w['beam'].addItem(label, value)
        w['beam'].setCurrentIndex(max(0, w['beam'].findData(self.settings.get('recognition/beam'))))
        w['beam'].currentIndexChanged.connect(lambda i: self.settings.set('recognition/beam', w['beam'].itemData(i)))
        self.row(grid, 4, self.t('beam'), w['beam'], width=280)
        w['low_cpu'] = QCheckBox(self.t('low_cpu'))
        w['low_cpu'].setChecked(self.settings.get('recognition/low_cpu'))
        w['low_cpu'].toggled.connect(lambda v: self.settings.set('recognition/low_cpu', bool(v)))
        self.row(grid, 5, '', w['low_cpu'])
        layout.addWidget(recognition)

        subtitles = Card()
        subtitles.box.addWidget(self.section(self.t('subtitles')))
        grid = self.form(subtitles)
        for index, (key, name, low, high, step) in enumerate(SUBTITLE_FIELDS):
            box = QSpinBox() if step == 1 else QDoubleSpinBox()
            box.setRange(low, high)
            box.setValue(self.settings.get(key))
            if step != 1:
                box.setSingleStep(step)
                box.setDecimals(1)
            box.valueChanged.connect(lambda value, k=key: self.srt_changed(k, value))
            w[key] = box
            self.row(grid, index, self.t(name), box, width=160)
        w['srt_error'] = QLabel()
        w['srt_error'].setObjectName('error')
        w['srt_error'].setWordWrap(True)
        subtitles.box.addWidget(w['srt_error'])
        w['preview'] = QLabel()
        w['preview'].setWordWrap(True)
        w['preview'].setStyleSheet(f"background:{self.p['bg']};border-radius:12px;padding:14px 18px;font-size:16px;")
        w['preview'].setSizePolicy(QSizePolicy.Policy.Preferred, QSizePolicy.Policy.Fixed)
        w['preview_result'] = QLabel()
        w['preview_result'].setObjectName('muted')
        grid.addWidget(w['preview'], len(SUBTITLE_FIELDS), 1)
        grid.addWidget(w['preview_result'], len(SUBTITLE_FIELDS) + 1, 1)
        self.update_preview()
        layout.addWidget(subtitles)

        output = Card()
        output.box.addWidget(self.section(self.t('output')))
        grid = self.form(output)
        w['folder'] = QLineEdit(self.settings.get('srt/folder'))
        w['folder'].setPlaceholderText(str(core.ROOT / 'subtitles'))
        w['folder'].textChanged.connect(lambda text: self.settings.set('srt/folder', text.strip()))
        browse = QPushButton(self.t('btn_browse'))
        browse.clicked.connect(self.browse_folder)
        self.row(grid, 0, self.t('srt_folder'), w['folder'], browse, hint=self.t('srt_folder_hint', path=core.ROOT / 'subtitles'), width=None)
        open_button = QPushButton(self.t('btn_open_folder'))
        open_button.setObjectName('ghost')
        open_button.clicked.connect(self.open_folder)
        grid.addWidget(open_button, 1, 1, Qt.AlignmentFlag.AlignTrailing)
        layout.addWidget(output)

        appearance = Card()
        appearance.box.addWidget(self.section(self.t('appearance')))
        grid = self.form(appearance)
        w['theme'] = self.combo()
        for label, value in ((self.t('theme_dark'), 'dark'), (self.t('theme_light'), 'light')):
            w['theme'].addItem(label, value)
        w['theme'].setCurrentIndex(max(0, w['theme'].findData(self.theme_name)))
        w['theme'].currentIndexChanged.connect(lambda i: self.change_theme(w['theme'].itemData(i)))
        self.row(grid, 0, self.t('theme'), w['theme'], width=280)
        w['lang'] = self.combo()
        for label, value in (('English', 'en'), ('فارسی', 'fa')):
            w['lang'].addItem(label, value)
        w['lang'].setCurrentIndex(max(0, w['lang'].findData(self.language)))
        w['lang'].currentIndexChanged.connect(lambda i: self.set_language(w['lang'].itemData(i)))
        self.row(grid, 1, self.t('ui_language'), w['lang'], width=280)
        reset = QPushButton(self.t('btn_reset'))
        reset.clicked.connect(self.reset_settings)
        grid.addWidget(reset, 2, 1, Qt.AlignmentFlag.AlignTrailing)
        layout.addWidget(appearance)
        layout.addStretch(1)
        return self.scrolled(page)

    def section(self, text):
        label = QLabel(text)
        label.setObjectName('h2')
        return label

    def model_changed(self, index):
        self.settings.set('recognition/model', self.w['model'].itemData(index))
        self.fill_languages()
        self.load_languages()
        if 'model_rows' in self.w:
            self.fill_models()

    def srt_changed(self, key, value):
        self.settings.set(key, value)
        self.update_preview()

    def update_preview(self):
        if 'preview' not in self.w:
            return
        errors = self.localized_errors()
        self.w['srt_error'].setText('\n'.join(errors))
        self.w['srt_error'].setVisible(bool(errors))
        text = self.t('preview_text_fa' if self.language == 'fa' else 'preview_text')
        words = [{'text': t, 'start': i * 0.45, 'end': (i + 1) * 0.45 - 0.05} for i, t in enumerate(text.split())]
        try:
            cues = build_subtitles(words, self.settings.subtitle_settings())
        except ValueError:
            cues = []
        muted = self.p['muted']
        parts = ''.join(
            f'<p style="margin:0 0 10px 0"><span style="color:{muted};font-size:12px">{i} · {format_timestamp(s.start)} → {format_timestamp(s.end)}</span><br>'
            + html.escape(s.text).replace('\n', '<br>') + '</p>' for i, s in enumerate(cues[:4], 1))
        preview = self.w['preview']
        preview.setText(parts)
        preview.setLayoutDirection(Qt.LayoutDirection.RightToLeft if is_rtl(text) else Qt.LayoutDirection.LeftToRight)
        self.w['preview_result'].setText(
            self.t('preview_result', count=len(cues), start=format_timestamp(cues[0].start), end=format_timestamp(cues[-1].end)) if cues else '')

    def browse_folder(self):
        path = QFileDialog.getExistingDirectory(self, self.t('srt_folder'), str(self.srt_folder()))
        if path:
            self.w['folder'].setText(path)

    def reset_settings(self):
        self.settings.reset()
        self.lang_codes.clear()
        self.rebuild()
        self.load_languages()


def main():
    if '--check-bundle' in sys.argv:
        from media_transcribe import decode_audio, find_ffmpeg
        import traceback
        import wave

        report = Path(sys.argv[sys.argv.index('--check-bundle') + 1])
        try:
            ffmpeg = find_ffmpeg()
            if not ffmpeg or not Path(ffmpeg).resolve().is_relative_to(Path(sys._MEIPASS).resolve()):
                raise RuntimeError(f'The packaged FFmpeg binary is missing, found {ffmpeg!r}.')
            sample = report.with_suffix('.wav')
            with wave.open(str(sample), 'wb') as sound:
                sound.setparams((1, 2, 16000, 0, 'NONE', 'not compressed'))
                sound.writeframes(bytes(32000))
            if len(decode_audio(sample, ffmpeg)) != 16000:
                raise RuntimeError('Packaged FFmpeg returned unexpected audio.')
            engine = core.Engine(core.model_path('en-fa.tzf'))
            engine.close()
        except Exception:
            report.write_text(traceback.format_exc(), encoding='utf-8')
            sys.exit(1)
        return
    app = QApplication(sys.argv)
    app.setApplicationName('RySRT')
    app.setOrganizationName('RySRT')
    app.setApplicationVersion(__version__)
    app.setStyle('Fusion')
    if 'Segoe UI' in QFontDatabase.families():
        app.setFont(QFont('Segoe UI', 10))
    app.setWindowIcon(QIcon(str(ASSETS / 'logo.png')))
    if len(sys.argv) > 2 and sys.argv[1] == '--paths':
        # RySRT --paths <file>: write where this copy keeps the engine, models and subtitles, for problem reports
        Path(sys.argv[2]).write_text('\n'.join(f'{key}: {value}' for key, value in (
            ('version', __version__), ('frozen', core.FROZEN), ('data folder', core.ROOT), ('engine', core.LIB),
            ('engine found', core.LIB.is_file()), ('started from inside the zip', core.PACKAGED_COPY))) + '\n', encoding='utf-8')
        return
    settings = Settings()
    if settings.backend.value('ui/language') is None and QLocale.system().language() == QLocale.Language.Persian:
        settings.set('ui/language', 'fa')
    window = MainWindow(settings)
    window.show()
    if '--smoke-test' in sys.argv:
        # CI starts the frozen executable with this flag: the window is built, then the app exits with code 0.
        QTimer.singleShot(3000, app.quit)
    sys.exit(app.exec())
