"""Qt style sheets for RySRT. $names are filled from the palette of the active theme."""

from pathlib import Path
from string import Template

ASSETS = Path(__file__).resolve().parents[1] / 'assets'

PALETTES = {
    'dark': dict(
        bg='#0B1020', rail='#0E1427', surface='#121829', surface2='#1B2340', border='#2A3350', text='#E6EAF2',
        muted='#8D97AD', accent='#7C5CFF', accent_hover='#8F73FF', accent_text='#B7A5FF', accent_soft='rgba(124, 92, 255, 0.3)',
        cyan='#22D3EE', danger='#FF4D6D', danger_hover='#FF6E88', success='#3DDC97', success_soft='rgba(61, 220, 151, 0.2)',
        warning='#FFC857', warning_soft='rgba(255, 200, 87, 0.15)', error_soft='rgba(255, 77, 109, 0.15)',
    ),
    'light': dict(
        bg='#F3F5FA', rail='#FFFFFF', surface='#FFFFFF', surface2='#EEF1F8', border='#D9DFEC', text='#141A2A',
        muted='#5F6B82', accent='#6A4CF5', accent_hover='#5B3DE6', accent_text='#5B3DE6', accent_soft='rgba(106, 76, 245, 0.15)',
        cyan='#0EA5C6', danger='#E8365C', danger_hover='#D2264C', success='#178F63', success_soft='rgba(23, 143, 99, 0.15)',
        warning='#9A6A00', warning_soft='rgba(255, 200, 87, 0.2)', error_soft='rgba(232, 54, 92, 0.12)',
    ),
}

STYLE = Template('''
QWidget { background: $bg; color: $text; font-size: 15px; }
QToolTip { background: $surface2; color: $text; border: 1px solid $border; padding: 6px 10px; }
QLabel { background: transparent; }
QWidget#cell { background: transparent; }
QFrame#root { background: $bg; border: none; }
QFrame#rail { background: $rail; border: none; }
QFrame[card="true"] { background: $surface; border: 1px solid $border; border-radius: 16px; }
QFrame[row="true"] { background: $surface2; border: 1px solid transparent; border-radius: 14px; }
QFrame[row="true"][current="true"] { border-color: $accent; }
QFrame[hairline="true"] { background: $border; border: none; max-height: 1px; min-height: 1px; }

QLabel#brand { font-size: 22px; font-weight: 700; }
QLabel#brand_sub { color: $muted; font-size: 12px; }
QLabel#h1 { font-size: 28px; font-weight: 700; }
QLabel#h2 { font-size: 18px; font-weight: 600; }
QLabel#body { font-size: 16px; }
QLabel#muted { color: $muted; }
QLabel#error { color: $danger; }
QLabel#banner { background: $warning_soft; border: 1px solid $warning; border-radius: 10px; padding: 8px 12px; }
QLabel#banner_error { background: $error_soft; border: 1px solid $danger; border-radius: 10px; padding: 8px 12px; }
QLabel#timer { font-family: "Cascadia Mono", Consolas, monospace; font-size: 24px; font-weight: 600; }
QLabel#code { font-family: "Cascadia Mono", Consolas, monospace; font-size: 12px; color: $muted; }
QLabel#chip { border-radius: 13px; padding: 4px 14px; font-size: 13px; font-weight: 600; }
QLabel#chip[state="idle"] { background: $surface2; color: $muted; }
QLabel#chip[state="busy"] { background: $accent_soft; color: $accent_text; }
QLabel#chip[state="live"] { background: $error_soft; color: $danger; }
QLabel#chip[state="ok"] { background: $success_soft; color: $success; }
QLabel#chip[state="error"] { background: $error_soft; color: $danger; }

QPushButton { background: $surface2; border: 1px solid $border; border-radius: 10px; padding: 8px 16px; }
QPushButton:hover { border-color: $accent; }
QPushButton:pressed { background: $border; }
QPushButton:disabled { color: $muted; border-color: $border; }
QPushButton:disabled:hover { border-color: $border; }
QPushButton#primary { background: $accent; border: 1px solid $accent; color: #FFFFFF; font-weight: 600; }
QPushButton#primary:hover { background: $accent_hover; border-color: $accent_hover; }
QPushButton#primary:disabled { background: $surface2; border-color: $border; color: $muted; }
QPushButton#danger { color: $danger; }
QPushButton#ghost { background: transparent; border: 1px solid transparent; color: $muted; }
QPushButton#ghost:hover { color: $text; background: $surface2; border-color: transparent; }
QPushButton#nav { text-align: left; padding: 10px 14px; border-radius: 12px; background: transparent; border: none;
                  color: $muted; font-size: 15px; font-weight: 600; }
QPushButton#nav:hover { background: $surface2; color: $text; }
QPushButton#nav:checked { background: $accent_soft; color: $accent_text; }
QPushButton#link { text-align: left; padding: 6px 14px; border-radius: 12px; background: transparent; border: none;
                   color: $muted; font-size: 13px; }
QPushButton#link:hover { background: $surface2; color: $text; }

QLineEdit, QPlainTextEdit, QTextBrowser, QTextEdit, QSpinBox, QDoubleSpinBox, QComboBox {
    background: $surface; border: 1px solid $border; border-radius: 10px; padding: 7px 10px;
    selection-background-color: $accent; selection-color: #FFFFFF; }
QLineEdit:focus, QPlainTextEdit:focus, QTextBrowser:focus, QTextEdit:focus, QSpinBox:focus, QDoubleSpinBox:focus, QComboBox:focus {
    border-color: $accent; }
QLineEdit:disabled, QSpinBox:disabled, QDoubleSpinBox:disabled, QComboBox:disabled { color: $muted; }
QComboBox { padding: 7px 30px; }
QComboBox::drop-down { subcontrol-origin: padding; subcontrol-position: center right; width: 30px; border: none; }
QComboBox::down-arrow { image: url($chevron); width: 12px; height: 12px; }
QComboBox QAbstractItemView { background: $surface; border: 1px solid $border; border-radius: 10px; padding: 4px;
                              selection-background-color: $accent_soft; selection-color: $text; outline: 0; }
QSpinBox::up-button, QSpinBox::down-button, QDoubleSpinBox::up-button, QDoubleSpinBox::down-button {
    width: 0; border: none; }
QTextEdit#transcript { font-size: 19px; background: $bg; }

QCheckBox { background: transparent; spacing: 10px; }
QCheckBox::indicator { width: 18px; height: 18px; border-radius: 6px; border: 1px solid $border; background: $surface; }
QCheckBox::indicator:hover { border-color: $accent; }
QCheckBox::indicator:checked { background: $accent; border-color: $accent; image: url($check); }

QProgressBar { background: $surface2; border: none; border-radius: 5px; min-height: 10px; max-height: 10px;
               color: transparent; }
QProgressBar::chunk { background: $gradient; border-radius: 5px; }

QListWidget { background: transparent; border: none; }
QListWidget::item { padding: 8px 10px; border-radius: 10px; font-size: 15px; }
QListWidget::item:selected { background: $accent_soft; color: $text; }
QListWidget::item:hover { background: $surface2; }
QPlainTextEdit#log { font-family: "Cascadia Mono", Consolas, monospace; font-size: 12px; }

QScrollArea, QStackedWidget, QSplitter { background: transparent; border: none; }
QScrollBar:vertical { background: transparent; width: 10px; margin: 2px; }
QScrollBar::handle:vertical { background: $border; border-radius: 4px; min-height: 30px; }
QScrollBar::handle:vertical:hover { background: $muted; }
QScrollBar::add-line, QScrollBar::sub-line, QScrollBar::add-page, QScrollBar::sub-page {
    height: 0; width: 0; background: transparent; border: none; }
QSplitter::handle { background: transparent; }
QStatusBar { background: transparent; color: $muted; }
QMessageBox { background: $surface; }
QDialogButtonBox QPushButton { min-width: 76px; }
''')


def stylesheet(theme):
    p = dict(PALETTES[theme])
    p['gradient'] = f'qlineargradient(x1:0, y1:0, x2:1, y2:0, stop:0 {p["accent"]}, stop:1 {p["cyan"]})'
    for name in ('chevron', 'check'):
        p[name] = (ASSETS / 'icons' / f'{name}-{theme}.png').as_posix()
    return STYLE.substitute(p)
