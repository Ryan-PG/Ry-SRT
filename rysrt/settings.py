"""Remembered preferences, stored with QSettings (registry on Windows, .plist on macOS, .conf on Linux)."""

from PySide6.QtCore import QSettings

AUTO_LANGUAGE = 'Auto (within model)'

DEFAULTS = {
    'ui/language': 'en',
    'ui/theme': 'dark',
    'recognition/model': 'en-fa',
    'recognition/language': AUTO_LANGUAGE,
    'recognition/threads': 2,
    'recognition/beam': 4,
    'recognition/low_cpu': False,
    'recognition/device': '',
    'srt/min_words': 4,
    'srt/max_words': 8,
    'srt/max_duration': 5.0,
    'srt/max_chars': 42,
    'srt/max_lines': 2,
    'srt/pause_gap': 0.6,
    'srt/save_interval': 5,
    'srt/folder': '',
}

INT_KEYS = [k for k in DEFAULTS if k.startswith('srt/') and k not in ('srt/max_duration', 'srt/pause_gap', 'srt/folder')]
INT_KEYS += ['recognition/threads', 'recognition/beam']
FLOAT_KEYS = ['srt/max_duration', 'srt/pause_gap']
BOOL_KEYS = ['recognition/low_cpu']


class Settings:
    def __init__(self, backend=None):
        self.backend = backend or QSettings('RySRT', 'RySRT')

    def get(self, key):
        value = self.backend.value(key, DEFAULTS[key])
        if key in INT_KEYS:
            return int(value)
        if key in FLOAT_KEYS:
            return float(value)
        if key in BOOL_KEYS:
            if isinstance(value, bool):
                return value
            return str(value).lower() in ('true', '1', 'yes', 'on')
        return value if value is not None else DEFAULTS[key]

    def set(self, key, value):
        self.backend.setValue(key, value)

    def reset(self):
        for key, value in DEFAULTS.items():
            if key not in ('ui/language', 'ui/theme'):
                self.backend.setValue(key, value)

    def subtitle_settings(self):
        from subtitle_srt import SubtitleSettings
        return SubtitleSettings(self.get('srt/min_words'), self.get('srt/max_words'), self.get('srt/max_duration'),
                                self.get('srt/max_chars'), self.get('srt/max_lines'), self.get('srt/pause_gap'))
