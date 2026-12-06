"""Where the frozen app keeps models, the engine and subtitles (tinyasr_core): next to the executable when that
folder can be written to, otherwise the per-user data folder; and how a package opened from inside the zip is told
apart. Run: python -m unittest discover -s tests"""
import ctypes
import os
import sys
import tempfile
import contextlib
import unittest
import unittest.mock
from pathlib import Path

TESTS = str(Path(__file__).resolve().parent)
for path in (TESTS, str(Path(TESTS).parent)):
    if path not in sys.path:
        sys.path.insert(0, path)

import tinyasr_core as core  # noqa: E402


def windows_only(test):
    """Skips the test anywhere but Windows."""
    return unittest.skipUnless(os.name == 'nt', 'Windows only')(test)


class PathTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.home, self.exe = Path(self.temp.name) / 'home', Path(self.temp.name) / 'program'
        self.exe.mkdir()

    def tearDown(self):
        self.temp.cleanup()

    def frozen(self, writable):
        """The executable is self.exe; its folder can or cannot be written to; the data folder is home/."""
        return (
            unittest.mock.patch.object(core, 'FROZEN', True),
            unittest.mock.patch.object(core, 'BASE_DIR', self.exe),
            # no engine anywhere unless a test writes one: this checkout may hold a built engine
            unittest.mock.patch.object(core, 'ROOT', self.home / 'tinyasr_data'),
            unittest.mock.patch.object(core, 'writable', lambda folder: writable),
            unittest.mock.patch.object(core, 'user_data_dir', lambda: self.home / 'tinyasr_data'),
        )

    def use(self, patches):
        stack = contextlib.ExitStack()
        for patch in patches:
            stack.enter_context(patch)
        return stack

    def test_writable(self):
        self.assertTrue(core.writable(self.exe))
        self.assertFalse(core.writable(self.exe / 'missing'))

    def test_same_folder(self):
        inner = self.exe / 'a' / 'b'
        inner.mkdir(parents=True)
        self.assertTrue(core.same_folder(inner, self.exe))
        self.assertTrue(core.same_folder(self.exe, self.exe))
        # a folder whose name merely starts with the same text is a different one
        self.assertFalse(core.same_folder(Path(str(self.exe) + 'x'), self.exe))
        self.assertFalse(core.same_folder(self.exe.parent, self.exe))

    @windows_only
    def test_same_folder_across_drives(self):
        self.assertFalse(core.same_folder(self.exe, 'Z:\\'))

    @windows_only
    def test_short_temp_path_is_the_same_folder(self):
        """The temp folder is reported with short names (RYANHE~1); the executable's path is not."""
        inner = self.exe / 'RySRT long folder name'
        inner.mkdir()
        short = ctypes.create_unicode_buffer(32768)
        ctypes.windll.kernel32.GetShortPathNameW(str(inner), short, len(short))
        self.assertIn('~', short.value)
        self.assertTrue(core.same_folder(inner, Path(short.value)))
        self.assertTrue(core.same_folder(Path(short.value), inner))

    def test_user_data_dir(self):
        with unittest.mock.patch.dict(os.environ, {'LOCALAPPDATA': '', 'XDG_DATA_HOME': ''}):
            with unittest.mock.patch.object(core.platform, 'system', lambda: 'Linux'):
                self.assertEqual(core.user_data_dir(), Path.home() / '.local' / 'share' / 'RySRT' / 'tinyasr_data')
        with unittest.mock.patch.dict(os.environ, {'LOCALAPPDATA': str(self.home)}), \
                unittest.mock.patch.object(core.platform, 'system', lambda: 'Windows'):
            self.assertEqual(core.user_data_dir(), self.home / 'RySRT' / 'tinyasr_data')
        with unittest.mock.patch.object(core.platform, 'system', lambda: 'Darwin'):
            self.assertEqual(core.user_data_dir(), Path.home() / 'Library' / 'Application Support' / 'RySRT' / 'tinyasr_data')

    def test_data_stays_next_to_the_executable(self):
        with self.use(self.frozen(writable=True)):
            self.assertEqual(core.data_root(), self.exe / 'tinyasr_data')

    def test_read_only_program_folder_falls_back_to_the_user_folder(self):
        with self.use(self.frozen(writable=False)):
            self.assertEqual(core.data_root(), self.home / 'tinyasr_data')

    def test_not_frozen_never_moves(self):
        with self.use(self.frozen(writable=False)[:2] + (unittest.mock.patch.object(core, 'FROZEN', False),)):
            self.assertEqual(core.data_root(), self.exe / 'tinyasr_data')

    def test_engine_bundled_with_the_program_is_used(self):
        lib = self.exe / 'tinyasr_data' / 'engine-src' / 'target' / 'release' / core.LIBNAME
        lib.parent.mkdir(parents=True)
        lib.write_bytes(b'dll')
        with self.use(self.frozen(writable=False)):
            root = core.data_root()
            self.assertEqual(root, self.home / 'tinyasr_data')
            self.assertEqual(core.engine_lib(root), lib)

    def test_engine_built_later_is_used_when_none_is_bundled(self):
        with self.use(self.frozen(writable=False)):
            root = core.data_root()
            self.assertEqual(core.engine_lib(root), root / 'engine-src' / 'target' / 'release' / core.LIBNAME)

    def inside_zip(self, exe_dir):
        with self.use(self.frozen(writable=True)):
            return core.inside_zip(exe_dir)

    def test_executable_in_the_temp_folder_without_an_engine_ran_from_inside_the_zip(self):
        with unittest.mock.patch.object(core.tempfile, 'gettempdir', lambda: str(self.exe.parent)):
            self.assertTrue(self.inside_zip(self.exe / 'Temp1_RySRT'))

    def test_extracted_folder_is_not_mistaken_for_the_zip(self):
        """The same package, extracted by hand into the temp folder and complete: it is not the zip case."""
        portable = self.exe / 'RySRT-portable'
        lib = portable / 'tinyasr_data' / 'engine-src' / 'target' / 'release' / core.LIBNAME
        lib.parent.mkdir(parents=True)
        lib.write_bytes(b'dll')
        with unittest.mock.patch.object(core.tempfile, 'gettempdir', lambda: str(self.exe)), \
                unittest.mock.patch.object(core, 'BASE_DIR', portable):
            self.assertFalse(core.inside_zip(portable))
            lib.unlink()
            with unittest.mock.patch.object(core, 'FROZEN', False):
                self.assertFalse(core.inside_zip(portable))

    def test_a_program_installed_outside_the_temp_folder_is_not_the_zip(self):
        with unittest.mock.patch.object(core.tempfile, 'gettempdir', lambda: str(self.exe / 'temp')):
            self.assertFalse(self.inside_zip(self.exe / 'Programs' / 'RySRT'))


if __name__ == '__main__':
    unittest.main()
