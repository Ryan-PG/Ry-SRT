"""Entry point: `python -m rysrt`, run_rysrt.bat / run_rysrt.sh, and the PyInstaller build (which runs this file as a
plain script, where the package name is not known)."""
import os
import sys

if __package__ in (None, ''):
    sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
    from rysrt.app import main
else:
    from .app import main

main()
