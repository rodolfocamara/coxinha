#!/usr/bin/env python3
"""Fail when private terms show up in text that becomes public.

The terms are private themselves, so they come from outside the repo: the
PUBLIC_TEXT_TERMS environment variable (a CI secret) or a local file, one
case-insensitive regex per line. Only locations are printed, never the match,
because CI logs are public too.

    check_public_text.py --tree
    check_public_text.py --commits origin/main..HEAD
    check_public_text.py --text pr-body.md
"""

import argparse
import os
import re
import subprocess
import sys
from pathlib import Path

LOCAL_TERMS = Path.home() / ".config/coxinha-hygiene/terms.txt"
# A short term can match by chance inside an embedded image.
INLINE_DATA = re.compile(r"base64,[A-Za-z0-9+/=]{200,}")


def load_terms():
    source = os.environ.get("PUBLIC_TEXT_TERMS", "")
    if not source.strip():
        path = Path(os.environ.get("COXINHA_PUBLIC_TERMS", LOCAL_TERMS))
        source = path.read_text(encoding="utf-8") if path.is_file() else ""
    lines = (line.strip() for line in source.splitlines())
    terms = [line for line in lines if line and not line.startswith("#")]
    return re.compile("|".join(f"(?:{t})" for t in terms), re.I) if terms else None


def git(*args):
    return subprocess.run(["git", *args], check=True, capture_output=True).stdout


def hits(terms, text):
    lines = INLINE_DATA.sub("base64,", text).split("\n")
    return [n for n, line in enumerate(lines, 1) if terms.search(line)]


def check_tree(terms):
    found = []
    for raw in filter(None, git("ls-files", "-z").split(b"\0")):
        name = raw.decode("utf-8", "replace")
        if terms.search(name):
            found.append(f"file name: {terms.sub('***', name)}")
        path = Path(os.fsdecode(raw))
        if path.is_symlink() or not path.is_file():
            continue
        data = path.read_bytes()
        if b"\0" not in data[:8000]:
            text = data.decode("utf-8", "replace")
            found += [f"{terms.sub('***', name)}:{n}" for n in hits(terms, text)]
    return found


def check_commits(terms, span):
    found = []
    for sha in git("rev-list", span).decode().split():
        text = git("show", "-s", "--format=%an%n%ae%n%cn%n%ce%n%B", sha)
        if terms.search(text.decode("utf-8", "replace")):
            found.append(f"commit {sha[:9]} (message or author)")
    return found


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--tree", action="store_true", help="tracked files")
    parser.add_argument("--commits", metavar="RANGE", help="messages and authors")
    parser.add_argument("--text", nargs="+", default=[], metavar="FILE")
    args = parser.parse_args(argv)
    if not (args.tree or args.commits or args.text):
        parser.error("nothing to check")

    terms = load_terms()
    if terms is None:
        # Expected on pull requests from forks, which get no secrets.
        print("::warning::no private terms configured, check skipped")
        return 0

    found = check_tree(terms) if args.tree else []
    if args.commits:
        found += check_commits(terms, args.commits)
    for name in args.text:
        text = Path(name).read_text(encoding="utf-8", errors="replace")
        found += [f"{Path(name).name}:{n}" for n in hits(terms, text)]

    for place in found:
        print(f"::error::private term in {place}")
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main())
