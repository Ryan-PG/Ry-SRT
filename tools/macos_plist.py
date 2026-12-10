import plistlib
import sys
from pathlib import Path

path, version = sys.argv[1:]
with Path(path).open('wb') as file:
    plistlib.dump({
        'CFBundleExecutable': 'RySRT',
        'CFBundleIdentifier': 'com.ryan-pg.rysrt',
        'CFBundleName': 'RySRT',
        'CFBundlePackageType': 'APPL',
        'CFBundleVersion': version,
        'NSMicrophoneUsageDescription': 'RySRT uses your microphone to generate subtitles locally.',
    }, file)
