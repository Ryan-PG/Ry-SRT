"""Writes the GitHub release notes: the change list, the files, and what is not in them.
Usage: python tools/release_notes.py --version 1.0.0 [--previous v0.9.0] [--tag v1.0.0] --out RELEASE_NOTES.md"""
import argparse
import subprocess
from pathlib import Path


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
    args = parser.parse_args()

    lines = changes(args.previous)
    since = f'since {args.previous}' if args.previous else 'since the first commit'
    notes = [f'# RySRT {args.version}', '',
             'Real-time, offline subtitles and transcripts: the text appears while you speak, nothing leaves your '
             'computer, and recorded files are transcribed faster than real time.', '',
             '## Read this before the first run', '',
             '**The models and the speech engine are not in these files.** They are about 35 MB per model plus the '
             'engine, and the engine has to be built **on the computer that runs RySRT**, for its own operating '
             'system. On first launch, open the **Models** page and:', '',
             '1. **Build the native engine.** This needs Git, Rust (<https://rustup.rs/>) and a C linker: on Windows '
             'the *Desktop development with C++* workload of Visual Studio Community or the C++ Build Tools. '
             'It takes a few minutes the first time.',
             '2. **Download a model.** `en-fa` understands Persian and English; every download also fetches '
             '`silero_vad.onnx`.', '',
             'Models and the engine are stored in `tinyasr_data/` next to the executable, so keep the program '
             'folder writable or copy the executable somewhere it is.', '']
    if any(name.endswith(('-macos-arm64.zip', '-macos-x64.zip')) for name in args.files):
        notes += ['### macOS', '',
                  'The app is **not signed with an Apple Developer certificate**, so Gatekeeper blocks it at '
                  'first. Unzip it, then run this once in Terminal (adjust the path):', '', '```sh',
                  'xattr -dr com.apple.quarantine /Applications/RySRT.app', '# or, for the single file:',
                  'xattr -d com.apple.quarantine ~/Downloads/RySRT', '```', '',
                  'Right-click → **Open** also works. Grant the app microphone access in '
                  '**System Settings → Privacy & Security → Microphone**.', '']
    if any(name.endswith(('-windows-x64.zip', '-windows-x64.exe')) for name in args.files):
        notes += ['### Windows', '',
                  'The executable and the installer are **not code-signed**, so SmartScreen shows "Windows '
                  'protected your PC". Click **More info → Run anyway**. Building the engine on Windows needs the '
                  'Visual Studio C++ Build Tools, see above.', '']
    notes += ['### Linux', '',
              'The single file needs Qt\'s system libraries: `sudo apt install libegl1 libgl1 libxkbcommon0 '
              'libfontconfig1 libportaudio2` on Debian/Ubuntu. Make it executable with `chmod +x RySRT`.', '',
              '## Files', '']
    notes += [f'- `{name}`' for name in args.files]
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
