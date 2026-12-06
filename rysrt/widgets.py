"""Small custom widgets for RySRT."""

from collections import deque

from PySide6.QtCore import QRectF, Qt
from PySide6.QtGui import QColor, QPainter, QPen
from PySide6.QtWidgets import QFrame, QListWidget, QListWidgetItem, QPushButton, QVBoxLayout, QWidget

from .i18n import is_rtl
from subtitle_srt import format_timestamp


def fill_cues(listing, subtitles):
    """Show subtitles as list items (time range, then text, right-aligned for right-to-left text). Rebuilds the list
    only when the subtitles changed since the last call for this widget."""
    signature = tuple((s.start, s.end, s.text) for s in subtitles)
    if signature == listing.property('cues'):
        return False
    listing.setProperty('cues', signature)
    listing.clear()
    for s in subtitles:
        item = QListWidgetItem(f'{format_timestamp(s.start)} → {format_timestamp(s.end)}\n{s.text}')
        side = Qt.AlignmentFlag.AlignRight if is_rtl(s.text) else Qt.AlignmentFlag.AlignLeft
        item.setTextAlignment(side | Qt.AlignmentFlag.AlignVCenter)
        item.setToolTip(s.text)
        listing.addItem(item)
    listing.scrollToBottom()
    return True


class Card(QFrame):
    """Rounded surface panel; style sheet selector QFrame[card="true"]. Layout goes into `box`."""
    def __init__(self, margins=(22, 18, 22, 20), spacing=12, parent=None):
        super().__init__(parent)
        self.setProperty('card', True)
        self.box = QVBoxLayout(self)
        self.box.setContentsMargins(*margins)
        self.box.setSpacing(spacing)


class LevelMeter(QWidget):
    """Scrolling input-level history drawn as rounded bars; push() is fed from the recorder's poll timer."""
    BARS = 96

    def __init__(self, low, high, rest, parent=None):
        super().__init__(parent)
        self.low, self.high, self.rest = QColor(low), QColor(high), QColor(rest)
        self.levels = deque([0.0] * self.BARS, maxlen=self.BARS)
        self.setFixedHeight(46)

    def push(self, level):
        self.levels.append(min(1.0, max(0.0, level)))
        self.update()

    def clear(self):
        self.levels = deque([0.0] * self.BARS, maxlen=self.BARS)
        self.update()

    def paintEvent(self, event):
        painter = QPainter(self)
        painter.setRenderHint(QPainter.RenderHint.Antialiasing)
        gap = 3.0
        width = (self.width() - gap * (self.BARS - 1)) / self.BARS
        height = self.height() - 4
        for i, level in enumerate(self.levels):
            color = self.rest if level < 0.015 else QColor(self.low).lerp(self.high, i / (self.BARS - 1))
            h = max(3.0, (level ** 0.6) * height)
            painter.fillRect(QRectF(i * (width + gap), (self.height() - h) / 2, width, h), color)
        painter.end()


class RecordButton(QPushButton):
    """Round record control: a red disc when idle, a stop symbol inside a red ring while recording."""
    def __init__(self, danger, danger_hover, surface, parent=None):
        super().__init__(parent)
        self.danger, self.danger_hover, self.surface = QColor(danger), QColor(danger_hover), QColor(surface)
        self.on = False
        self.setFixedSize(88, 88)
        self.setCursor(Qt.CursorShape.PointingHandCursor)

    def set_on(self, on):
        if on != self.on:
            self.on = on
            self.update()

    def paintEvent(self, event):
        painter = QPainter(self)
        painter.setRenderHint(QPainter.RenderHint.Antialiasing)
        center = self.rect().center()
        x, y = center.x() + 1, center.y() + 1
        white = QColor('#FFFFFF')
        if self.on:
            painter.setBrush(self.surface)
            painter.setPen(QPen(self.danger, 3))
            painter.drawEllipse(QRectF(x - 41, y - 41, 82, 82))
            painter.setBrush(white)
            painter.setPen(QPen(Qt.PenStyle.NoPen))
            painter.drawRoundedRect(QRectF(x - 12, y - 12, 24, 24), 6, 6)
        else:
            halo = QColor(self.danger)
            halo.setAlphaF(0.22 if self.underMouse() else 0.12)
            painter.setBrush(halo)
            painter.setPen(QPen(Qt.PenStyle.NoPen))
            painter.drawEllipse(QRectF(x - 44, y - 44, 88, 88))
            painter.setBrush(self.danger_hover if self.underMouse() else self.danger)
            painter.drawEllipse(QRectF(x - 31, y - 31, 62, 62))
            painter.setBrush(white)
            painter.drawEllipse(QRectF(x - 5.5, y - 5.5, 11, 11))
            painter.setBrush(Qt.BrushStyle.NoBrush)
            painter.setPen(QPen(white, 2))
            painter.drawEllipse(QRectF(x - 13, y - 13, 26, 26))
        painter.end()
