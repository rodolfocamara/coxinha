import contextlib
import os
from pathlib import Path
import shutil
import sqlite3
import subprocess
import tarfile
import tempfile
import unittest
from unittest.mock import patch

import coxinha_backup as backup


class BackupTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        base = Path(tmp.name)
        self.live, self.local, self.disk = base / "live", base / "local", base / "disk"
        self.local.mkdir()
        self.disk.mkdir()
        self.key = base / "identity"
        (self.live / backup.PROFILES).parent.mkdir(parents=True)
        with contextlib.closing(sqlite3.connect(self.live / backup.PROFILES)) as db:
            db.execute("CREATE TABLE person(id INTEGER)")
        self.db = sqlite3.connect(self.live / backup.DB)
        self.addCleanup(self.db.close)
        self.db.execute("PRAGMA journal_mode=WAL")
        self.db.execute("CREATE TABLE meeting(capture_state TEXT)")
        self.db.execute("INSERT INTO meeting VALUES ('finished')")
        self.db.commit()
        self.board = backup.VAULT / ".coxinha/board.json"
        self.audio = backup.LIB / "raw/example/mic.wav"
        for path in [self.board, self.audio, backup.VAULT / ".coxinha/index.db",
                     backup.VAULT / "notes/example.md", backup.APP / "auto-record.json"]:
            (self.live / path).parent.mkdir(parents=True, exist_ok=True)
            (self.live / path).write_bytes(b"example")

    def save(self, number=1):
        return backup.local(self.live, self.local, f"coxinha-v1-20260101T000000000000Z-{number:012}")

    def test_online_restore_and_rotation(self):
        first = self.save()
        self.assertEqual(backup.verify(first), 1)
        self.assertFalse((first / backup.VAULT / ".coxinha/index.db").exists())
        self.assertTrue((first / self.audio).is_file())
        (self.live / self.board).write_text("changed")
        self.assertEqual((first / self.board).read_bytes(), b"example")
        sentinel = self.local / "unrelated"
        sentinel.touch()
        second = self.save(2)
        self.assertEqual(backup.current(self.local), second)
        self.assertFalse(first.exists())
        self.assertTrue(sentinel.exists())
        with self.assertRaises(FileExistsError):
            backup.restore(second, self.live, None)
        (second / self.audio).write_text("changed")
        with self.assertRaises(ValueError):
            backup.verify(second)

    def test_capture_and_changes_keep_prior(self):
        first = self.save()
        self.db.execute("INSERT INTO meeting VALUES ('recording')")
        self.db.commit()
        with self.assertRaises(backup.Retry):
            self.save(2)
        self.db.execute("UPDATE meeting SET capture_state='finished'")
        self.db.commit()
        original = backup.clone

        def mutate(src, dst):
            original(src, dst)
            if src == self.live / self.board:
                src.write_text("updated")

        with patch.object(backup, "clone", mutate), self.assertRaises(backup.Retry):
            self.save(2)
        self.assertEqual(backup.current(self.local), first)
        self.assertEqual(backup.verify(first), 1)

    def test_regression_and_database_race_preserve_verified_generation(self):
        self.db.execute("INSERT INTO meeting VALUES ('finished')")
        self.db.commit()
        first = self.save()
        self.db.execute("DELETE FROM meeting WHERE rowid=2")
        self.db.commit()
        with self.assertRaisesRegex(backup.Rejected, "decreased"):
            self.save(2)
        self.assertEqual(backup.verify(first), 2)
        original = backup.clone

        def change_db(src, dst):
            original(src, dst)
            if src == self.live / self.board:
                self.db.execute("INSERT INTO meeting VALUES ('new')")
                self.db.commit()

        with patch.object(backup, "clone", change_db), self.assertRaises(backup.Retry):
            self.save(2)
        self.assertEqual(backup.current(self.local), first)

    def test_incomplete_source_and_invalid_store(self):
        first = self.save()
        (self.live / self.board).unlink()
        with self.assertRaises(backup.Rejected):
            self.save(2)
        (self.live / backup.PROFILES).write_bytes(b"invalid sqlite")
        with self.assertRaises(sqlite3.DatabaseError):
            self.save(2)
        self.assertEqual(backup.verify(first), 1)

    def test_unmounted_and_links(self):
        with backup.mounted_destination(self.disk, Path("archive")) as destination:
            self.assertIsNone(destination)
        self.assertFalse(list(self.disk.iterdir()))
        with self.assertRaises(ValueError):
            with backup.mounted_destination(self.disk, Path("../escape")):
                self.fail()
        (self.live / "vault/link").symlink_to(self.disk)
        with self.assertRaises(ValueError):
            self.save()

    @unittest.skipUnless(shutil.which("age") and shutil.which("age-keygen"), "age required")
    def test_weekly_and_authenticated_restore(self):
        subprocess.run(["age-keygen", "-o", self.key], check=True, stderr=subprocess.DEVNULL)
        sentinel = self.disk / "other.tar.age"
        sentinel.touch()
        for i in range(3):
            src = self.save(i)
            backup.weekly(src, self.local, self.disk, self.key, audio=i == 2)
        files = sorted(self.disk.glob("coxinha-*.age"))
        self.assertEqual(len(files), 2)
        self.assertTrue(sentinel.exists())
        for i, file in enumerate(files):
            dest = self.local / f"restore-{i}"
            backup.restore(file, dest, self.key)
            self.assertEqual((dest / self.audio).exists(), bool(i))
            self.assertTrue((dest / self.board).is_file())
        files[0].write_bytes(files[0].read_bytes()[:-1])
        with self.assertRaises((ValueError, EOFError, tarfile.ReadError)):
            backup.restore(files[0], self.local / "damaged", self.key)

    def test_build_scratch(self):
        scratch = Path(subprocess.check_output(
            [Path(__file__).with_name("stage-linux.sh"), "sh", "-c", 'echo "$TMPDIR"'],
            env={**os.environ, "XDG_CACHE_HOME": str(self.local)}, text=True).strip())
        self.assertTrue(scratch.is_relative_to(self.local))
        self.assertFalse(scratch.exists())


if __name__ == "__main__":
    unittest.main()
