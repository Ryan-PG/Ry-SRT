"""Writes the GitHub release notes: the change list, the files, and what is not in them.
Usage: python tools/release_notes.py --version 1.0.0 [--previous v0.9.0] [--tag v1.0.0] --out RELEASE_NOTES.md"""
import argparse
import re
import subprocess
from pathlib import Path

# what each file is, by the part of its name after the version
WHAT = {'windows-x64-portable.zip': ' — **Portable**: unzip it anywhere and run `RySRT.exe`; the engine is included.',
        'linux-x64-portable.zip': ' — **Portable**: unpack it anywhere and run `RySRT`; the engine is included.',
        'macos-arm64-portable.zip': ' — **Portable** for Apple silicon Macs: unzip it and open `RySRT.app`.',
        'macos-x64-portable.zip': ' — **Portable** for Intel Macs: unzip it and open `RySRT.app`.',
        'exe': ' — the installer: shortcuts and an uninstall entry; the engine is included.',
        'whl': ' — the Python package, for people who already have Python.'}


def key(name):
    """The part of a file name after the version: RySRT-1.0.0-windows-x64-portable.zip -> windows-x64-portable.zip."""
    return re.sub(r'^RySRT-(Setup-)?[\d.]+-', '', name) if '-portable.' in name else name.rsplit('.', 1)[-1]


def changes(previous):
    """One line per commit since the previous tag (the whole history for the first release)."""
    rev = f'{previous}..HEAD' if previous else 'HEAD'
    log = subprocess.run(['git', 'log', '--no-merges', '--format=%s', rev], check=True, capture_output=True, text=True).stdout
    return [line for line in log.splitlines() if line.strip()]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--version', required=True)
    parser.add_argument('--previous', default='')
    parser.add_argument('--tag', default='')
    parser.add_argument('--files', nargs='*', default=[])
    parser.add_argument('--out', required=True)
    parser.add_argument('--windows-signed', default='false', choices=('true', 'false'),
                        help='true when the workflow signed the Windows files: a certificate secret is configured')
    args = parser.parse_args()
    signed = args.windows_signed == 'true'

    lines = changes(args.previous)
    since = f'since {args.previous}' if args.previous else 'since the first commit'
    notes = [f'# RySRT {args.version}', '',
             'Real-time, offline subtitles and transcripts: the text appears while you speak, nothing leaves your '
             'computer, and recorded files are transcribed faster than real time.', '',
             '## Read this before the first run', '',
             'Extract the entire portable ZIP and open RySRT. The engine, FFmpeg and the Persian/English model '
             'are included and ready for offline use. The Models page offers optional downloads for other languages.', '']
    if any(name.endswith(('-macos-arm64-portable.zip', '-macos-x64-portable.zip')) for name in args.files):
        notes += ['### macOS', '',
                  'Open RySRT.app from the extracted folder. The app is ad-hoc signed. If macOS blocks first launch, '
                  'allow it in System Settings → Privacy & Security. Grant microphone access for live recording.', '']
    if any(name.endswith(('-windows-x64-portable.zip', '-windows-x64.exe')) for name in args.files):
        notes += ['### Windows', '']
        if not signed:
            notes += ['The executable and the installer are **not code-signed**, so SmartScreen shows "Windows '
                      'protected your PC". Click **More info → Run anyway**.', '']
        else:
            notes += ['The executable and the installer are code-signed. SmartScreen may still show "Windows '
                      'protected your PC" until the certificate has been known for a while: click **More info → '
                      'Run anyway**.', '']
    notes += ['### Linux', '',
              'On an x64 desktop with Ubuntu 22.04 or a compatible newer distribution, extract the ZIP and run '
              '`RySRT`. Extractors that discard Unix file permissions require `chmod +x RySRT`.', '',
              '## Files', '']
    notes += [f'- `{name}`{WHAT.get(key(name), "")}' for name in args.files]
    notes += ['', '`SHA256SUMS` holds the checksum of every file: `sha256sum -c SHA256SUMS` on Linux, '
              '`shasum -a 256 -c SHA256SUMS` on macOS, `certutil -hashfile <file> SHA256` on Windows.', '',
              f'## Changes {since}', '']
    notes += [f'- {line}' for line in lines] or ['- No commits found.']
    notes += ['', '## Install with pip', '',
              'The wheel is for people who already have Python 3.10 or later:', '', '```sh',
              'python -m pip install rysrt-{}-py3-none-any.whl'.format(args.version), 'rysrt', '```', '',
              'It installs the same desktop app (`rysrt` command) along with the `tinyasr_streamlit.py` web UI '
              'module (`python -m streamlit run <path to tinyasr_streamlit.py>`).', '']
    if args.tag:
        notes += [f'Full diff: https://github.com/Ryan-PG/Ry-SRT/compare/{args.previous}...{args.tag}' if args.previous
                  else f'Tag: https://github.com/Ryan-PG/Ry-SRT/releases/tag/{args.tag}', '']
    Path(args.out).write_text('\n'.join(notes), encoding='utf-8', newline='\n')
    print(f'wrote {args.out}: {len(args.files)} files, {len(lines)} commits')


if __name__ == '__main__':
    main()
