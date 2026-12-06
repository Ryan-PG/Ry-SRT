#!/usr/bin/env sh
# Starts the RySRT desktop app, creating the virtual environment on first use.
set -eu
cd "$(dirname "$0")"
if [ ! -x .venv/bin/python ]; then
  python3 -m venv .venv
  .venv/bin/python -m pip install -r requirements.txt
fi
exec .venv/bin/python -m rysrt
