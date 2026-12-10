"""Starts the frozen executable with --smoke-test and requires it to exit with code 0 on its own.
Usage: python tools/smoke_exe.py <executable> [timeout seconds] [check flag]"""
import os
import platform
import subprocess
import sys
import tempfile
from pathlib import Path

exe = os.path.abspath(sys.argv[1])
timeout = float(sys.argv[2]) if len(sys.argv) > 2 else 90
env = dict(os.environ, QT_QPA_PLATFORM='offscreen')
flag = sys.argv[3] if len(sys.argv) > 3 else '--smoke-test'
with tempfile.TemporaryDirectory() as folder:
    report = Path(folder) / 'bundle.log'
    args = [exe, flag]
    if flag == '--check-bundle':
        args.append(str(report))
    try:
        code = subprocess.run(args, env=env, timeout=timeout,
                              start_new_session=platform.system() != 'Windows').returncode
    except subprocess.TimeoutExpired:
        sys.exit(f'{exe} did not exit within {timeout:.0f} s ({flag})')
    if report.is_file():
        print(report.read_text(encoding='utf-8'))
    sys.exit(0) if code == 0 else sys.exit(f'{exe} exited with code {code} ({flag})')
