"""Mounted storage and streaming age archives for coxinha_backup."""
import contextlib
import gzip
import io
import json
import os
from pathlib import Path
import shutil
import stat
import subprocess
import tarfile


@contextlib.contextmanager
def mounted_destination(mount, folder):
    if not mount.is_absolute() or not folder.parts or folder.is_absolute() or ".." in folder.parts:
        raise ValueError("expected a mount and relative folder")
    flags = os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW
    # Hold the mount open even during an unmount. A device number check alone
    # cannot distinguish an automount placeholder from a real volume.
    with contextlib.ExitStack() as stack:
        try:
            fd = os.open(mount, flags)
        except FileNotFoundError:
            yield None
            return
        stack.callback(os.close, fd)
        info = Path(f"/proc/self/fdinfo/{fd}").read_text().splitlines()
        number = next(line.split()[1] for line in info if line.startswith("mnt_id:"))
        table = Path("/proc/self/mountinfo").read_text().splitlines()
        entry = next((line for line in table if line.startswith(number + " ")), None)
        if not entry or entry.split(" - ")[1].split()[0] == "autofs":
            yield None
            return
        point = entry.split()[4].replace(r"\040", " ").replace(r"\134", "\\")
        if mount != Path(point) or mount == Path("/"):
            yield None
            return
        for part in folder.parts:
            with contextlib.suppress(FileExistsError):
                os.mkdir(part, mode=0o700, dir_fd=fd)
            fd = os.open(part, flags, dir_fd=fd)
            stack.callback(os.close, fd)
        yield Path(f"/proc/self/fd/{fd}")


def pack(source, report, name, key, stream, compress):
    if key.lstat().st_mode & 0o077 or not stat.S_ISREG(key.lstat().st_mode):
        raise ValueError("recovery identity must be private")
    recipient = subprocess.check_output(["age-keygen", "-y", key], stderr=subprocess.DEVNULL)
    args = ["age", "-r", recipient.decode().strip()]
    with subprocess.Popen(args, stdin=subprocess.PIPE, stdout=stream,
                          stderr=subprocess.DEVNULL) as proc:
        with contextlib.ExitStack() as stack:
            output = stack.enter_context(proc.stdin)
            if compress:
                output = stack.enter_context(gzip.GzipFile(
                    fileobj=output, mode="wb", compresslevel=1))
            tar = stack.enter_context(tarfile.open(fileobj=output, mode="w|"))
            data = json.dumps(report).encode()
            header = tarfile.TarInfo(name)
            header.size = len(data)
            tar.addfile(header, io.BytesIO(data))
            for path in report["sha256"]:
                tar.add(source / path, arcname=path, recursive=False)
        if proc.wait():
            raise ValueError("archive encryption failed")


def unpack(archive, target, key):
    args = ["age", "-d", "-i", key]
    with archive.open("rb") as stream, subprocess.Popen(
        args, stdin=stream, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL
    ) as proc:
        with proc.stdout:
            with tarfile.open(fileobj=proc.stdout, mode="r|*") as tar:
                for entry in tar:
                    path = Path(entry.name)
                    if not entry.isfile() or path.is_absolute() or ".." in path.parts:
                        raise ValueError("unexpected archive entry")
                    dest = target / path
                    dest.parent.mkdir(parents=True, exist_ok=True)
                    with tar.extractfile(entry) as src, dest.open("xb") as dst:
                        shutil.copyfileobj(src, dst)
            # Verify the final authenticated chunk, including tar padding.
            while proc.stdout.read(65536):
                pass
        if proc.wait():
            raise ValueError("archive decryption failed")
