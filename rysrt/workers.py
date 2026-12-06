"""Background jobs on QThread workers with progress reporting."""

from PySide6.QtCore import QThread, Signal


class Worker(QThread):
    """Runs fn(progress, *args) off the UI thread. `progress` is a callable taking (fraction, message)."""
    progress = Signal(float, str)
    done = Signal(object)
    failed = Signal(str)
    finished_job = Signal()

    def __init__(self, fn, *args, parent=None):
        super().__init__(parent)
        self.fn, self.args = fn, args

    def run(self):
        try:
            self.done.emit(self.fn(self.progress.emit, *self.args))
        except Exception as e:  # reported to the UI; the application must keep running
            self.failed.emit(str(e))
        finally:
            self.finished_job.emit()
