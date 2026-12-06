"""Video page of RySRT: transcribe a recorded video or audio file and save .srt and .txt next to it."""
import threading
from pathlib import Path

from PySide6.QtCore import Signal, Qt, QUrl
from PySide6.QtGui import QDesktopServices
from PySide6.QtWidgets import QFileDialog, QFrame, QHBoxLayout, QLabel, QListWidget, QProgressBar, QPushButton, QVBoxLayout, QWidget

import tinyasr_core as core
from media_transcribe import MEDIA_FILTER, duration_label, find_ffmpeg, transcribe_media
from .i18n import is_rtl
from .widgets import fill_cues
from .workers import Worker


class DropArea(QFrame):
    """The whole page accepts a file dropped from the file manager."""
    dropped = Signal(str)

    def dragEnterEvent(self, event):
        if event.mimeData().hasUrls() and any(url.isLocalFile() for url in event.mimeData().urls()):
            event.acceptProposedAction()
        else:
            event.ignore()

    def dropEvent(self, event):
        for url in event.mimeData().urls():
            if url.isLocalFile():
                self.dropped.emit(url.toLocalFile())
                return


class VideoPageMixin:
    """Mixed into the main window; uses its t(), p(), settings, model_path(), model_ready(), w and workers."""

    def video_page(self):
        w = self.w
        page = DropArea()
        page.dropped.connect(self.start_video)
        layout = QVBoxLayout(page)
        layout.setContentsMargins(28, 22, 28, 22)
        layout.setSpacing(16)
        title = QLabel(self.t('nav_video'))
        title.setObjectName('h1')
        layout.addWidget(title)
        hint = QLabel(self.t('video_hint'))
        hint.setObjectName('muted')
        hint.setWordWrap(True)
        layout.addWidget(hint)

        drop = QFrame()
        drop.setProperty('card', True)
        box = QVBoxLayout(drop)
        box.setContentsMargins(28, 40, 28, 40)
        box.setSpacing(14)
        invitation = QLabel(self.t('video_drop'))
        invitation.setObjectName('h2')
        invitation.setAlignment(Qt.AlignmentFlag.AlignCenter)
        box.addWidget(invitation)
        formats = QLabel('MP4 · MKV · MOV · WEBM · MP3 · WAV · M4A · OGG · FLAC')
        formats.setObjectName('muted')
        formats.setAlignment(Qt.AlignmentFlag.AlignCenter)
        box.addWidget(formats)
        row = QHBoxLayout()
        row.addStretch(1)
        w['video_choose'] = QPushButton(self.t('btn_choose'))
        w['video_choose'].setObjectName('primary')
        w['video_choose'].clicked.connect(self.choose_video)
        row.addWidget(w['video_choose'])
        row.addStretch(1)
        box.addLayout(row)
        layout.addWidget(drop)

        panel = QFrame()
        panel.setProperty('card', True)
        body = QVBoxLayout(panel)
        body.setContentsMargins(22, 18, 22, 20)
        body.setSpacing(12)
        w['video_path'] = QLabel()
        w['video_path'].setTextInteractionFlags(Qt.TextInteractionFlag.TextSelectableByMouse)
        body.addWidget(w['video_path'])
        uses = QLabel(self.t('video_uses_settings'))
        uses.setObjectName('muted')
        uses.setWordWrap(True)
        body.addWidget(uses)
        progress = QHBoxLayout()
        w['video_bar'] = QProgressBar()
        w['video_bar'].setTextVisible(False)
        w['video_status'] = QLabel()
        w['video_status'].setObjectName('body')
        w['video_cancel'] = QPushButton(self.t('btn_cancel'))
        w['video_cancel'].clicked.connect(self.cancel_video)
        progress.addWidget(w['video_bar'])
        progress.addWidget(w['video_status'])
        progress.addWidget(w['video_cancel'])
        body.addLayout(progress)
        w['video_banner'] = QLabel()
        w['video_banner'].setWordWrap(True)
        body.addWidget(w['video_banner'])
        w['video_result'] = QLabel()
        w['video_result'].setObjectName('body')
        w['video_result'].setWordWrap(True)
        body.addWidget(w['video_result'])
        w['video_cues'] = QListWidget()
        w['video_cues'].setWordWrap(True)
        w['video_cues'].setSelectionMode(QListWidget.SelectionMode.NoSelection)
        w['video_cues'].setMinimumHeight(260)
        body.addWidget(w['video_cues'], 1)
        actions = QHBoxLayout()
        actions.addStretch(1)
        w['video_save'] = QPushButton(self.t('btn_save_srt'))
        w['video_save'].clicked.connect(self.save_video_srt)
        w['video_open'] = QPushButton(self.t('btn_open_folder'))
        w['video_open'].clicked.connect(self.open_video_folder)
        actions.addWidget(w['video_save'])
        actions.addWidget(w['video_open'])
        body.addLayout(actions)
        w['video_panel'] = panel
        layout.addWidget(panel)
        layout.addStretch(1)
        self.render_video()
        return page

    def choose_video(self):
        path, _ = QFileDialog.getOpenFileName(self, self.t('btn_choose'), str(Path.home()), MEDIA_FILTER)
        if path:
            self.start_video(path)

    def start_video(self, path):
        if self.file_job:
            self.notify(self.t('video_busy'))
            return
        path = Path(path)
        errors = self.localized_errors()
        reason = ''
        if not core.LIB.is_file() or not self.model_ready():
            reason = self.t('need_setup')
        elif errors:
            reason = self.settings_banner()
        elif not find_ffmpeg():
            reason = self.t('ffmpeg_missing')
        elif not path.is_file():
            reason = self.t('decode_failed', error=path)
        if reason:
            self.last_file, self.file_error = None, reason
            self.show_page(2)
            self.render_video()
            return
        self.file_error = None
        self.last_file = None
        self.file_cancel.clear()
        job = self.file_job = {'path': path, 'fraction': 0.0, 'message': '', 'store': None}
        language = self.settings.get('recognition/language')

        def run(progress, path):
            def report(fraction, done, total):
                progress(fraction, self.t('video_progress', percent=fraction * 100, done=duration_label(done), total=duration_label(total)))

            def on_store(store):
                job['store'] = store

            return transcribe_media(path, path.parent, self.settings.subtitle_settings(),
                                    lambda: core.Engine(self.model_path(), self.settings.get('recognition/threads')),
                                    language, self.settings.get('recognition/beam'), report, self.file_cancel.is_set, on_store)

        worker = Worker(run, path, parent=self)
        worker.progress.connect(self.on_video_progress)
        worker.done.connect(self.on_video_done)
        worker.failed.connect(self.on_video_failed)
        self.workers.append(worker)
        self.show_page(2)
        self.render_video()
        worker.start()

    def cancel_video(self):
        if self.file_job:
            self.file_cancel.set()
            self.w['video_cancel'].setEnabled(False)
            self.w['video_status'].setText(self.t('video_cancelling'))

    def on_video_progress(self, fraction, message):
        if self.file_job:
            self.file_job.update(fraction=fraction, message=message)
            self.render_video()

    def on_video_done(self, result):
        if self.file_job:
            self.last_file = {'path': self.file_job['path'], 'result': result}
            self.file_job = None
            self.render_video()

    def on_video_failed(self, message):
        if self.file_job:
            self.last_file = None
            self.file_error = message
            self.file_job = None
            self.render_video()

    def render_video(self):
        if 'video_panel' not in self.w:
            return
        w, job = self.w, self.file_job
        current = job or self.last_file
        result = current.get('result') if current else None
        store = (job['store'] if job else result['store']) if current else None
        w['video_panel'].setVisible(bool(current or self.file_error))
        w['video_choose'].setEnabled(not job)
        w['video_path'].setText(current['path'].name if current else '')
        w['video_path'].setToolTip(str(current['path']) if current else '')
        w['video_bar'].setVisible(bool(job))
        w['video_cancel'].setVisible(bool(job))
        w['video_cancel'].setEnabled(bool(job) and not self.file_cancel.is_set())
        if job:
            w['video_bar'].setValue(round(job['fraction'] * 100))
            if not self.file_cancel.is_set():
                w['video_status'].setText(job['message'] or self.t('video_reading'))
        elif result:
            w['video_status'].setText(self.t('video_duration', time=duration_label(result['seconds'])))
        else:
            w['video_status'].setText('')
        error = self.file_error or (store.error if store else '')
        banner = w['video_banner']
        banner.setObjectName('banner_error' if error else 'banner')
        banner.setText(error)
        banner.setVisible(bool(error))
        banner.style().unpolish(banner)
        banner.style().polish(banner)
        if result:
            text = (self.t('video_cancelled') + ' ' if not result['complete'] else '')
            text += self.t('video_done', count=result['count'], path=result['store'].path.name) if result['count'] else self.t('video_no_speech')
            w['video_result'].setText(text)
        else:
            w['video_result'].setText('')
        fill_cues(w['video_cues'], store.subtitles if store else [])
        w['video_save'].setEnabled(bool(store and store.read()))
        w['video_open'].setEnabled(bool(current))

    def save_video_srt(self):
        current = self.last_file
        data = current['result']['store'].read() if current else None
        if not data:
            self.notify(self.t('no_subtitles'))
            return
        path, _ = QFileDialog.getSaveFileName(self, self.t('btn_save_srt'), str(current['result']['store'].path), 'SubRip (*.srt)')
        if path:
            Path(path).write_bytes(data)
            self.notify(self.t('saved', path=path))

    def open_video_folder(self):
        current = self.file_job or self.last_file
        if current:
            QDesktopServices.openUrl(QUrl.fromLocalFile(str(current['path'].parent)))
