# Builds a single-file desktop executable: dist/RySRT (RySRT.exe on Windows).
#   .venv\Scripts\python -m PyInstaller rysrt.spec        (Windows)
#   .venv/bin/python -m PyInstaller rysrt.spec            (Linux / macOS)
# Models, the native engine and subtitles are not bundled: they are downloaded or built next to the executable.
# The native engine must be built for the same OS and architecture as the machine that runs the executable.
import os
import sys
import subprocess
from PyInstaller.utils.hooks import collect_data_files

binaries = []
if sys.platform == 'linux':
    library = subprocess.check_output(['gcc', '-print-file-name=libportaudio.so.2'], text=True).strip()
    if os.path.isabs(library):
        binaries.append((library, '.'))

root = os.path.abspath(os.path.dirname(SPEC)) if 'SPEC' in globals() else os.getcwd()
block_cipher = None

a = Analysis(
    [os.path.join(root, 'rysrt', '__main__.py')],
    pathex=[root],
    binaries=binaries,
    datas=[(os.path.join(root, 'assets'), 'assets')] + collect_data_files('imageio_ffmpeg'),
    hiddenimports=['sounddevice', '_sounddevice'],
    hookspath=[],
    hooksconfig={},
    runtime_hooks=[],
    excludes=['tkinter', 'streamlit', 'pandas', 'matplotlib', 'pytest'],
    win_no_prefer_redirects=False,
    win_prefer_directories=False,
    cipher=block_cipher,
    noarchive=False,
)
pyz = PYZ(a.pure, a.zipped_data, cipher=block_cipher)

exe = EXE(
    pyz,
    a.scripts,
    a.binaries,
    a.zipfiles,
    a.datas,
    [],
    name='RySRT',
    debug=False,
    bootloader_ignore_signals=False,
    strip=False,
    upx=False,
    upx_exclude=[],
    runtime_tmpdir=None,
    console=False,
    disable_windowed_traceback=False,
    argv_emulation=False,
    target_arch=None,
    codesign_identity=None,
    entitlements_file=None,
    icon=os.path.join(root, 'assets', 'logo.ico') if sys.platform == 'win32' else None,
)
