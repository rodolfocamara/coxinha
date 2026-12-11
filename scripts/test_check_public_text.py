import contextlib
import io
import os
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import check_public_text as check


class CheckPublicText(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.addCleanup(os.chdir, os.getcwd())
        os.chdir(temp.name)
        self.git("init", "-q")

    def git(self, *args):
        identity = ["-c", "user.name=Ana", "-c", "user.email=ana@example.com"]
        subprocess.run(["git", *identity, "-c", "core.hooksPath=/dev/null", *args], check=True)

    def run_check(self, *argv, terms="# comment\nacme corp\n"):
        out = io.StringIO()
        env = {"PUBLIC_TEXT_TERMS": terms, "COXINHA_PUBLIC_TERMS": "/nonexistent"}
        with mock.patch.dict(os.environ, env), contextlib.redirect_stdout(out):
            return check.main(list(argv)), out.getvalue()

    def test_reports_the_line_without_the_term(self):
        Path("note.md").write_text("fine\nmet ACME Corp today\n")
        self.git("add", ".")
        code, out = self.run_check("--tree")
        self.assertEqual(code, 1)
        self.assertIn("note.md:2", out)
        self.assertNotIn("acme", out.lower())

    def test_hides_the_term_in_a_file_name(self):
        Path("acme corp.md").write_text("fine\n")
        self.git("add", ".")
        code, out = self.run_check("--tree")
        self.assertEqual(code, 1)
        self.assertNotIn("acme", out.lower())

    def test_reads_commit_messages(self):
        self.git("commit", "-q", "--allow-empty", "-m", "fix: sync\n\nSeen at Acme Corp")
        code, out = self.run_check("--commits", "HEAD")
        self.assertEqual(code, 1)
        self.assertIn("commit ", out)

    def test_reads_a_text_file_and_ignores_embedded_images(self):
        Path("body.md").write_text("clean\n")
        Path("page.html").write_text("base64," + "acme" * 60)
        self.assertEqual(self.run_check("--text", "body.md")[0], 0)
        self.assertEqual(self.run_check("--text", "page.html", terms="acme")[0], 0)
        Path("body.md").write_text("for acme corp\n")
        self.assertEqual(self.run_check("--text", "body.md")[0], 1)

    def test_skips_without_terms(self):
        code, out = self.run_check("--tree", terms="")
        self.assertEqual(code, 0)
        self.assertIn("skipped", out)


if __name__ == "__main__":
    unittest.main()
