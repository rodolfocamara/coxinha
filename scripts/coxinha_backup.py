#!/usr/bin/env python3
"""Verified Linux profile backups. See docs/backup.md."""
import argparse
import contextlib
import datetime
import fcntl
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import sqlite3
import stat
import subprocess
import sys
import tempfile
import time
import uuid

from backup_archive import mounted_destination, pack, unpack

APP = Path("data/br.dev.coxinha.app")
LIB = APP / "meeting-library"
DB = LIB / "meetings.db"
PROFILES = LIB / "private/profiles.db"
VAULT = Path("vault")
INDEX = VAULT / ".coxinha/index.db"
RECORDER_SOCKET = LIB / "private/recorder-v1.sock"
RUNTIME = {"logs", "CacheStorage", "WebKitCache", "mediakeys", "storage",
           "hsts-storage.sqlite", "hsts-storage.sqlite-wal", "hsts-storage.sqlite-shm",
           "hsts-storage.sqlite-journal", "cookies.sqlite", "cookies.sqlite-wal",
           "cookies.sqlite-shm", "cookies.sqlite-journal"}
MANIFEST = "coxinha-backup.json"
NAME = r"coxinha-v1-\d{8}T\d{12}Z-[a-f0-9]{12}"
HOME = Path.home()


class Rejected(ValueError):
    """Safe to report without disclosing profile contents."""


class Retry(Exception):
    pass


def require(ok, reason):
    if not ok:
        raise Rejected(reason)


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def walk(root, *, live=None):
    for path in root.iterdir():
        if live and root == live / APP and path.name in RUNTIME:
            continue
        mode = path.lstat().st_mode
        if live and path == live / RECORDER_SOCKET and stat.S_ISSOCK(mode):
            continue
        if stat.S_ISDIR(mode):
            yield from walk(path, live=live)
        else:
            require(stat.S_ISREG(mode), "unsupported file or link")
            yield path


def store_paths(paths):
    stores = {DB, PROFILES}
    for path in paths:
        if path == INDEX or (path.parent == APP / "localstorage" and
                             path.suffix == ".localstorage"):
            stores.add(path)
    return stores


def inventory(profile):
    for folder in (APP.parent, APP, LIB, LIB / "private", VAULT):
        require(stat.S_ISDIR((profile / folder).lstat().st_mode), "missing or linked directory")
    paths = {f.relative_to(profile) for folder in (APP, VAULT)
             for f in walk(profile / folder, live=profile)}
    stores = store_paths(paths)
    skip = {LIB / "library.lock", LIB / "private/recorder.lock"}
    for db in stores:
        skip.update(Path(str(db) + suffix) for suffix in ("", "-wal", "-shm", "-journal"))
    result = {}
    for path in paths - skip:
        if path.is_relative_to(VAULT / ".coxinha/logs"):
            continue
        if path.suffix == ".lock" and path.is_relative_to(VAULT / ".coxinha"):
            continue
        result[path] = stamp(profile / path)
    require(any(p.is_relative_to(VAULT) for p in result), "empty vault")
    return result, stores


def stamp(path):
    s = path.lstat()
    require(stat.S_ISREG(s.st_mode), "expected regular file")
    return s.st_dev, s.st_ino, s.st_size, s.st_mtime_ns, s.st_ctime_ns


def database(path, immutable=False):
    stamp(path)
    uri = path.absolute().as_uri() + "?mode=ro" + ("&immutable=1" if immutable else "")
    return contextlib.closing(sqlite3.connect(uri, uri=True, timeout=3))


def counts(db):
    meetings, active = db.execute(
        "SELECT count(*), sum(capture_state='recording') FROM meeting"
    ).fetchone()
    if active:
        raise Retry("capture active")
    require(meetings, "empty meeting library")
    return meetings


def version(db):
    return db.execute("PRAGMA data_version").fetchone()[0]


def clone(src, dst):
    dst.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run(["cp", "--reflink=auto", "--", src, dst], check=True,
                   stderr=subprocess.DEVNULL)


def capture(profile, out):
    deadline = time.monotonic() + 120

    def progress(*_):
        if time.monotonic() > deadline:
            raise Retry("database busy")

    files, paths = inventory(profile)
    with contextlib.ExitStack() as stack:
        stores = {p: stack.enter_context(database(profile / p)) for p in paths}
        versions = [(version(db), stamp(profile / p)[:2]) for p, db in stores.items()]
        total = counts(stores[DB])
        for path, db in stores.items():
            (out / path).parent.mkdir(parents=True, exist_ok=True)
            with contextlib.closing(sqlite3.connect(out / path)) as dest:
                db.backup(dest, pages=256, progress=progress)
        for path in files:
            clone(profile / path, out / path)
        if ((files, paths) != inventory(profile) or
                versions != [(version(db), stamp(profile / p)[:2]) for p, db in stores.items()]):
            raise Retry("source changed")
    return total


def manifest(root, total):
    return {"format": 1, "meetings": total, "sha256": {
        str(p.relative_to(root)): digest(p) for p in walk(root)
        if p != root / MANIFEST
    }}


def verify(root):
    report = json.loads((root / MANIFEST).read_bytes())
    for path in store_paths(p.relative_to(root) for p in walk(root)):
        with database(root / path, immutable=True) as db:
            require(db.execute("PRAGMA integrity_check").fetchall() == [("ok",)],
                    "database integrity failure")
            if path == DB:
                total = counts(db)
            elif path == PROFILES:
                db.execute("SELECT count(*) FROM person")
    require(manifest(root, total) == report, "restore mismatch")
    return total


def restore(source, target, key, expected=None):
    # Never extract over a live or existing profile.
    target.mkdir(mode=0o700)
    if source.is_dir():
        for path in walk(source):
            clone(path, target / path.relative_to(source))
    else:
        unpack(source, target, key)
    if expected is not None:
        require(json.loads((target / MANIFEST).read_bytes()) == expected, "wrong generation")
    total = verify(target)
    paths = [Path(p) for p in json.loads((target / MANIFEST).read_bytes())["sha256"]]
    tracks = sum(p.suffix.lower() == ".wav" for p in paths)
    print(f"Restore verified: {total} meetings, {tracks} WAV files, "
          f"{len(store_paths(paths))} databases OK, {len(paths)} file hashes OK", flush=True)


def sync_dir(directory):
    fd = os.open(directory, os.O_DIRECTORY)
    try:
        os.fsync(fd)
    finally:
        os.close(fd)


def current(root):
    pointer = root / "latest"
    if not os.path.lexists(pointer):
        return None
    name = os.readlink(pointer)
    require(re.fullmatch(NAME, name), "unexpected backup pointer")
    path = root / name
    require(not path.is_symlink() and (path / MANIFEST).is_file(), "invalid prior generation")
    return path


def local(profile, root, name):
    old = current(root)
    with tempfile.TemporaryDirectory(dir=root) as tmp:
        work = Path(tmp)
        snapshot = work / "profile"
        total = capture(profile, snapshot)
        if old:
            prior = json.loads((old / MANIFEST).read_bytes())
            require(total >= prior["meetings"], "meeting count decreased")
            for path in (LIB / "raw", VAULT / ".coxinha/board.json"):
                require(not (old / path).exists() or (snapshot / path).exists(),
                        "missing previously backed up data")
        report = manifest(snapshot, total)
        (snapshot / MANIFEST).write_text(json.dumps(report))
        restore(snapshot, work / "restore", None, report)
        for file in walk(snapshot):
            with file.open("rb") as stream:
                os.fsync(stream.fileno())
        for directory, _, _ in os.walk(snapshot, topdown=False):
            sync_dir(directory)
        snapshot.rename(root / name)
        (work / "latest").symlink_to(name)
        sync_dir(root)
        os.replace(work / "latest", root / "latest")
        sync_dir(root)
    if old and prior.get("format") == 1 and set(prior["sha256"]) == {
        str(p.relative_to(old)) for p in walk(old) if p != old / MANIFEST
    }:
        shutil.rmtree(old)
    return root / name


def weekly(source, root, destination, key, audio):
    report = json.loads((source / MANIFEST).read_bytes())
    if not audio:
        report["sha256"] = {
            p: h for p, h in report["sha256"].items()
            if Path(p).suffix.lower() not in (".wav", ".pcm", ".flac", ".ogg", ".mp3", ".m4a", ".opus")
        }
    final = destination / (source.name + ".tar.gz.age")
    temp = final.with_suffix(".partial")
    require(not os.path.lexists(final), "archive exists")
    ledger = root / "weekly.json"
    history = json.loads(ledger.read_bytes()) if ledger.exists() else []
    with temp.open("xb") as stream:
        try:
            pack(source, report, MANIFEST, key, stream)
            os.fsync(stream.fileno())
            with tempfile.TemporaryDirectory(dir=root) as tmp:
                restore(temp, Path(tmp) / "restore", key, report)
        except BaseException:
            temp.unlink(missing_ok=True)
            raise
    temp.rename(final)
    # Rotate only this installation's successfully restored archives.
    history.append(final.name)
    for name in history[:-2]:
        if re.fullmatch(NAME + r"\.tar(?:\.gz)?\.age", name):
            (destination / name).unlink(missing_ok=True)
    with tempfile.TemporaryDirectory(dir=root) as tmp:
        staged = Path(tmp) / "history"
        staged.write_text(json.dumps(history[-2:]))
        staged.replace(ledger)
    print("Encrypted weekly archive verified")


def main():
    os.umask(0o077)
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=["daily", "weekly", "restore"])
    parser.add_argument("--profile", type=Path, default=os.getenv(
        "COXINHA_BACKUP_PROFILE", HOME / ".local/share/coxinha"))
    parser.add_argument("--root", type=Path, default=os.getenv(
        "COXINHA_BACKUP_ROOT", HOME / ".local/share/coxinha-backups"))
    parser.add_argument("--key", type=Path, default=HOME / ".config/coxinha-backup/identity")
    parser.add_argument("--mount", type=Path, default=os.getenv("COXINHA_BACKUP_MOUNT"))
    parser.add_argument("--folder", type=Path, default=os.getenv("COXINHA_BACKUP_FOLDER", "coxinha"))
    parser.add_argument("--include-audio", action="store_true",
                        default=os.getenv("COXINHA_BACKUP_AUDIO") == "1")
    parser.add_argument("--source", type=Path)
    parser.add_argument("--to", type=Path)
    args = parser.parse_args()
    profile, root = args.profile.resolve(), args.root.resolve()
    if args.action == "restore":
        require(args.source and args.to, "provide --source and --to")
        require(not args.to.resolve().is_relative_to(args.source.resolve()), "overlapping paths")
        require(not args.to.resolve().is_relative_to(profile), "live profile")
        return restore(args.source, args.to, args.key)
    require(not root.is_relative_to(profile) and not profile.is_relative_to(root),
            "backup and profile overlap")
    root.mkdir(mode=0o700, parents=True, exist_ok=True)
    require(root.stat().st_uid == os.getuid() and not root.stat().st_mode & 0o077,
            "backup root must be private")
    with (root / ".lock").open("a") as lock, contextlib.ExitStack() as stack:
        fcntl.flock(lock, fcntl.LOCK_EX)
        if args.action == "weekly":
            require(args.mount, "provide --mount")
            destination = stack.enter_context(mounted_destination(args.mount, args.folder))
            if destination is None:
                print("Skipped: destination not mounted")
                return
            require(args.key.is_file(), "missing recovery identity")
        name = datetime.datetime.now(datetime.timezone.utc).strftime("coxinha-v1-%Y%m%dT%H%M%S%fZ-")
        source = local(profile, root, name + uuid.uuid4().hex[:12])
        if args.action == "weekly":
            weekly(source, root, destination, args.key, args.include_audio)


if __name__ == "__main__":
    try:
        main()
    except Retry as exc:
        sys.exit(f"Deferred: {exc}")
    except Rejected as exc:
        sys.exit(f"Backup rejected: {exc}")
    except Exception as exc:
        # Library paths and SQLite values may contain personal information.
        sys.exit(f"Backup failed ({type(exc).__name__})")
