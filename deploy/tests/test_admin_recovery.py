"""Recovery must never restore a publicly known password or follow an output symlink."""
import contextlib
import importlib.util
import io
import os
import pathlib
import stat
import sys
import tempfile
import types
import unittest
from unittest import mock


class RecoveryTests(unittest.TestCase):
    def module(self):
        class Cursor:
            def __enter__(self): return self
            def __exit__(self, *args): return False
            def execute(self, *args): pass
            def fetchall(self): return [('existing-admin',)]
        class Connection:
            def __enter__(self): return self
            def __exit__(self, *args): return False
            def cursor(self): return Cursor()
        class SQL(str):
            def format(self, *args): return self
        psycopg = types.ModuleType('psycopg')
        psycopg.connect = lambda *_: Connection()
        psycopg.sql = types.SimpleNamespace(SQL=SQL, Identifier=SQL)
        argon = types.ModuleType('argon2')
        argon.PasswordHasher = lambda **_: types.SimpleNamespace(hash=lambda value: 'HASH-ONLY')
        path = pathlib.Path(__file__).resolve().parents[1] / 'reset-admin-access.py'
        spec = importlib.util.spec_from_file_location('recovery_under_test', path)
        module = importlib.util.module_from_spec(spec)
        with mock.patch.dict(sys.modules, {'psycopg': psycopg, 'argon2': argon}): spec.loader.exec_module(module)
        return module

    def test_random_password_is_private_and_never_printed(self):
        module = self.module()
        with tempfile.TemporaryDirectory() as directory:
            path = pathlib.Path(directory) / 'recovery.txt'
            with mock.patch.dict(os.environ, {'DATABASE_URL': 'LOCAL-FAKE', 'NUMAMATSU_RECOVERY_OUTPUT': str(path)}):
                output = io.StringIO()
                with contextlib.redirect_stdout(output): module.reset()
                first = path.read_text().strip()
                self.assertGreaterEqual(len(first), 32)
                self.assertNotIn(first, output.getvalue())
                self.assertNotEqual(first, 'admin')
                self.assertEqual(stat.S_IMODE(path.stat().st_mode), 0o600)
                with self.assertRaises(FileExistsError): module.reset()
                path.unlink()
                with contextlib.redirect_stdout(output): module.reset()
                self.assertNotEqual(first, path.read_text().strip())

    def test_recovery_refuses_a_symlink_output(self):
        module = self.module()
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            target = root / 'protected'
            target.write_text('unchanged')
            link = root / 'recovery.txt'
            link.symlink_to(target)
            with mock.patch.dict(os.environ, {'DATABASE_URL': 'LOCAL-FAKE', 'NUMAMATSU_RECOVERY_OUTPUT': str(link)}):
                with self.assertRaises(OSError): module.reset()
            self.assertEqual(target.read_text(), 'unchanged')
