"""Renders the SVG sources in assets/ to the PNG files used by the README, the desktop app icon and its UI icons.
The banner text is drawn here with real fonts, because Qt's SVG renderer does not fall back across font families.
Run after changing a source: python tools/make_assets.py
"""
import sys
from pathlib import Path

from PySide6.QtCore import QByteArray, QPointF, QRectF, Qt
from PySide6.QtGui import QColor, QFont, QFontDatabase, QFontMetricsF, QImage, QPainter, QPen
from PySide6.QtSvg import QSvgRenderer
from PySide6.QtWidgets import QApplication

PROJECT = Path(__file__).resolve().parents[1]
ASSETS = PROJECT / 'assets'
ICONS = ASSETS / 'icons'
FONT = 'Segoe UI'


def svg(body, size=24):
    return f'<svg xmlns="http://www.w3.org/2000/svg" width="{size}" height="{size}" viewBox="0 0 24 24">{body}</svg>'


def icon(name, icon_color, surface_color):
    """Line icons; the tokens ICON and SURFACE take the colours of the theme they are drawn for."""
    paths = {
        'record': '<circle cx="12" cy="12" r="8.2" fill="none" stroke="ICON" stroke-width="2.2"/>'
                  '<circle cx="12" cy="12" r="4.2" fill="ICON"/>',
        'stop': '<rect x="5.5" y="5.5" width="13" height="13" rx="4" fill="ICON"/>',
        'models': '<rect x="3.5" y="3.5" width="17" height="5" rx="2.5" fill="ICON"/>'
                  '<rect x="3.5" y="9.5" width="17" height="5" rx="2.5" fill="ICON" opacity=".6"/>'
                  '<rect x="3.5" y="15.5" width="17" height="5" rx="2.5" fill="ICON" opacity=".3"/>',
        'settings': '<rect x="3" y="5.9" width="18" height="2.2" rx="1.1" fill="ICON"/>'
                    '<circle cx="15" cy="7" r="3.3" fill="ICON" stroke="SURFACE" stroke-width="2"/>'
                    '<rect x="3" y="10.9" width="18" height="2.2" rx="1.1" fill="ICON"/>'
                    '<circle cx="8" cy="12" r="3.3" fill="ICON" stroke="SURFACE" stroke-width="2"/>'
                    '<rect x="3" y="15.9" width="18" height="2.2" rx="1.1" fill="ICON"/>'
                    '<circle cx="12.5" cy="17" r="3.3" fill="ICON" stroke="SURFACE" stroke-width="2"/>',
        'video': '<rect x="2.5" y="4.5" width="19" height="15" rx="4" fill="none" stroke="ICON" stroke-width="2.2"/>'
                  '<path d="M10.2 8.6l5.2 3.4-5.2 3.4z" fill="ICON" stroke="ICON" stroke-width="1.6" stroke-linejoin="round"/>',
        'chevron': '<path d="M2.2 4.2l3.8 3.8 3.8-3.8" fill="none" stroke="ICON" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>',
        'check': '<path d="M2.4 6.2l2.6 2.6 4.6-5" fill="none" stroke="ICON" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>',
        # GitHub's mark (github.com/primer/octicons, MIT)
        'github': '<path d="M8 0C3.58 0 0 3.58 0 8c0 3.54 2.29 6.53 5.47 7.59.4.07.55-.17.55-.38 0-.19-.01-.82-.01-1.49-2.01.37-2.53-.49-2.69-.94-.09-.23-.48-.94-.82-1.13'
                  '-.28-.15-.68-.52-.01-.53.63-.01 1.08.58 1.23.82.72 1.21 1.87.87 2.33.66.07-.52.28-.87.51-1.07-1.78-.2-3.64-.89-3.64-3.95'
                  ' 0-.87.31-1.59.82-2.15-.08-.2-.36-1.02.08-2.12 0 0 .67-.21 2.2.82.64-.18 1.32-.27 2-.27.68 0 1.36.09 2 .27 1.53-1.04 2.2-.82 2.2-.82'
                  '.44 1.1.16 1.92.08 2.12.51.56.82 1.27.82 2.15 0 3.07-1.87 3.75-3.65 3.95.29.25.54.73.54 1.48 0 1.07-.01 1.93-.01 2.2 0 .21.15.46.55.38A8.012 8.012 0 0 0 16 8'
                  'c0-4.42-3.58-8-8-8z" fill="ICON" transform="translate(4 4)"/>',
    }
    body = paths[name].replace('ICON', icon_color).replace('SURFACE', surface_color)
    return svg(body, 12 if name in ('chevron', 'check') else 24)


def painter_for(width, height):
    image = QImage(width, height, QImage.Format.Format_ARGB32)
    image.fill(QColor(0, 0, 0, 0))
    painter = QPainter(image)
    painter.setRenderHint(QPainter.RenderHint.Antialiasing)
    painter.setRenderHint(QPainter.RenderHint.TextAntialiasing)
    return image, painter


def render(source, target, width, height=None):
    """`source` is an SVG document (str) or the name of an .svg file in assets/."""
    image, painter = painter_for(width, height or width)
    if source.startswith('<'):
        QSvgRenderer(QByteArray(source.encode('utf-8'))).render(painter, QRectF(image.rect()))
    else:
        QSvgRenderer(str(ASSETS / f'{source}.svg')).render(painter, QRectF(image.rect()))
    painter.end()
    image.save(str(target))
    print('wrote', target, image.width(), 'x', image.height())


def banner():
    """banner.svg artwork plus its title, tagline and chips (the text lives here, not in the SVG: see banner.svg)."""
    image, painter = painter_for(2560, 800)
    QSvgRenderer(str(ASSETS / 'banner.svg')).render(painter, QRectF(image.rect()))

    title = QFont(FONT, 232, QFont.Weight.Bold)
    title.setLetterSpacing(QFont.SpacingType.AbsoluteSpacing, -6)
    painter.setFont(title)
    painter.setPen(QColor('#FFFFFF'))
    painter.drawText(QPointF(800, 364), 'Ry')
    painter.setPen(QColor('#8FE9F7'))
    painter.drawText(QPointF(800 + QFontMetricsF(title).horizontalAdvance('Ry'), 364), 'SRT')
    # 46 px keeps the tagline clear of the caption card, which starts at x = 2200
    painter.setFont(QFont(FONT, 46))
    painter.setPen(QColor('#B9C2D6'))
    painter.drawText(QPointF(808, 476), 'Real-time offline subtitles for your microphone')

    chip_font = QFont(FONT, 34, QFont.Weight.DemiBold)
    metrics = QFontMetricsF(chip_font)
    # (label, colour, text colour, fill alpha, line alpha); the first row is the claim the app makes
    rows = (
        (540, (('Real-time', '#FF4D6D', '#FFD1DA', 0.24, 0.8), ('Faster than real time', '#22D3EE', '#A6F0FA', 0.18, 0.7),
               ('100% local', '#7C5CFF', '#D6CBFF', 0.2, 0.6), ('SRT + TXT', '#FFFFFF', '#E6EAF2', 0.07, 0.22))),
        (644, (('Windows · macOS · Linux', '#FFFFFF', '#E6EAF2', 0.07, 0.22), ('English · Persian & more', '#FFFFFF', '#E6EAF2', 0.07, 0.22))),
    )
    right_edge, lowest = 0.0, 0.0
    for top, chips in rows:
        x = 808.0
        for label, color, text_color, fill_alpha, line_alpha in chips:
            width = metrics.horizontalAdvance(label) + 56
            fill, stroke = QColor(color), QColor(color)
            fill.setAlphaF(fill_alpha)
            stroke.setAlphaF(line_alpha)
            painter.setBrush(fill)
            painter.setPen(QPen(stroke, 2))
            painter.drawRoundedRect(QRectF(x, top, width, 78), 39, 39)
            painter.setBrush(Qt.BrushStyle.NoBrush)
            painter.setFont(chip_font)
            painter.setPen(QColor(text_color))
            painter.drawText(QRectF(x, top, width, 78), int(Qt.AlignmentFlag.AlignCenter), label)
            x += width + 24
        right_edge, lowest = max(right_edge, x - 24), max(lowest, top + 78)
    painter.end()
    image.save(str(ASSETS / 'banner.png'))
    print('wrote', ASSETS / 'banner.png', image.width(), 'x', image.height(), f'- chips end at x={right_edge:.0f} (caption card starts at 2200), y={lowest:.0f} (canvas is 800 high), '
                 f'tagline ends at x={800 + QFontMetricsF(QFont(FONT, 46)).horizontalAdvance("Real-time offline subtitles for your microphone"):.0f}')


if __name__ == '__main__':
    app = QApplication(sys.argv)
    print(FONT, 'available' if FONT in QFontDatabase.families() else 'MISSING (text falls back to another font)')
    sys.path.insert(0, str(PROJECT))
    from rysrt.theme import PALETTES

    ICONS.mkdir(exist_ok=True)
    for theme, p in PALETTES.items():
        icon_color = p['text'] if theme == 'dark' else p['muted']
        for name in ('record', 'models', 'video', 'settings', 'github'):
            render(icon(name, icon_color, p['rail']), ICONS / f'{name}-{theme}.png', 96)
        for name in ('chevron', 'check'):
            render(icon(name, icon_color, p['rail']), ICONS / f'{name}-{theme}.png', 12)
    render('logo', ASSETS / 'logo.png', 256)
    QImage(str(ASSETS / 'logo.png')).save(str(ASSETS / 'logo.ico'), 'ICO')
    print('wrote', ASSETS / 'logo.ico')
    banner()
