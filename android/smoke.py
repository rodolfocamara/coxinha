"""Run from the repository root against a dedicated, empty API 35 emulator."""
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
import time
import xml.etree.ElementTree as ET

PACKAGE = "app.coxinha.recorder"
CLI = "target/debug/coxinha-meetings"
SERIAL = os.environ["ANDROID_SERIAL"]


def adb(*args):
    return subprocess.check_output(["adb", "-s", SERIAL, *args], text=True, timeout=40).strip()


def shell(*args):
    return adb("shell", *args)


def ui():
    assert "dumped" in shell("uiautomator", "dump", "/sdcard/recorder-test.xml")
    doc = ET.fromstring(shell("cat", "/sdcard/recorder-test.xml"))
    return {
        node.get("resource-id").split("/")[-1] or node.get("text").lower(): node
        for node in doc.iter("node")
    }


def tap(key):
    tap_node(ui()[key])


def tap_node(node):
    x, y, right, bottom = map(int, re.findall(r"\d+", node.get("bounds")))
    shell("input", "tap", str((x + right) // 2), str((y + bottom) // 2))
    time.sleep(1)


def size():
    listing = shell("run-as", PACKAGE, "ls", "-l", "files")
    return max(int(line.split()[4]) for line in listing.splitlines() if line.endswith(".pcm"))


def launch():
    shell("am", "start", "-W", "-n", PACKAGE + "/.MainActivity")
    time.sleep(1)


def record():
    tap("create")
    tap("title")
    shell("input", "text", "Synthetic")
    shell("input", "keyevent", "BACK")
    tap("action")


def transfer():
    with tempfile.TemporaryDirectory() as directory:
        root = Path(directory)
        profile = root / "profile"
        adb("pull", "/sdcard/Download/Coxinha", str(root / "usb"))
        wav, = (root / "usb").glob("*.wav")
        partial = root / "partial.wav"
        with wav.open("rb") as src:
            partial.write_bytes(src.read(96000))

        def meetings():
            return json.loads(subprocess.check_output([CLI, "list", profile]))

        assert subprocess.run([CLI, "import-audio", profile, "partial", partial]).returncode
        assert meetings() == []
        for _ in range(2):
            subprocess.run([CLI, "import-audio", profile, wav.stem, wav], check=True)
        meeting, = meetings()
        assert meeting[1] == "Synthetic"
        with wav.open("rb") as src, (profile / "raw" / meeting[0] / "mic.wav").open("rb") as dst:
            src.seek(40)
            chunk = int.from_bytes(src.read(4), "little")
            body = json.loads(src.read(chunk - 32))["notes"]
            assert re.fullmatch(r"Draft\n\[\d+:\d+:\d+\] Review", body), body
            src.seek(52 + chunk)
            dst.seek(44)
            while block := src.read(65536):
                assert dst.read(len(block)) == block
            assert not dst.read(1)
        print("One verified meeting after partial import, retry and replay")


def main():
    if not SERIAL.startswith("emulator-") or shell("getprop", "ro.kernel.qemu") != "1":
        raise SystemExit("Use a dedicated emulator with host microphone disabled")
    if shell("pm", "list", "packages", PACKAGE):
        raise SystemExit("Use a fresh emulator")
    adb("install", "-g", "android/build/outputs/apk/debug/CoxinhaRecorder-debug.apk")
    launch()
    # The emulator launcher can put a system dialog over the first activity.
    if any("quickstep isn" in n.get("text", "").lower() for n in ui().values()):
        shell("input", "keyevent", "BACK")
        launch()
    record()
    assert "history" not in ui()
    tap("notes")
    shell("input", "text", "Draft")
    shell("input", "keyevent", "BACK")
    assert "Saved on device" in ui()["note_status"].get("text")
    tap("back")
    assert "Return to recording" in ui()["create"].get("text")
    tap("create")
    assert ui()["notes"].get("text") == "Draft"
    before = size()
    shell("input", "keyevent", "SLEEP")
    seconds = int(os.getenv("LOCK_SECONDS", "90"))
    time.sleep(seconds)
    assert "mWakefulness=Asleep" in shell("dumpsys power | grep mWakefulness=")
    growth = size() - before
    print("Screen off", seconds, "seconds,", growth, "new PCM bytes", flush=True)
    assert growth >= (seconds - 2) * 96000
    shell("input", "keyevent", "WAKEUP")
    shell("wm", "dismiss-keyguard")
    time.sleep(1)
    tap("action")
    paused = size()
    time.sleep(2)
    tap("stamp")
    shell("input", "text", "Review")
    nodes = ui()
    assert nodes["notes"].get("text") == "Draft\n[" + nodes["timer"].get("text") + "] Review"
    assert size() == paused
    tap("action")
    assert size() > paused
    adb("emu", "gsm", "call", "5551234")
    time.sleep(3)
    adb("emu", "gsm", "accept", "5551234")
    time.sleep(3)
    adb("emu", "gsm", "cancel", "5551234")
    time.sleep(2)
    launch()
    assert "interrupted" in ui()["state"].get("text")
    tap("action")
    time.sleep(2)
    saved = size()
    shell("am", "force-stop", PACKAGE)
    launch()
    assert size() >= saved and "interrupted recording" in " ".join(ui())
    tap("synthetic")
    assert any("Draft" in n.get("text", "") and "Review" in n.get("text", "") for n in ui().values())
    # The moving seek bar prevents UI Automator from reaching idle during playback.
    play = ui()["play"]
    tap_node(play)
    time.sleep(2)
    tap_node(play)
    nodes = ui()
    elapsed = nodes["elapsed"].get("text")
    assert nodes["play"].get("content-desc") == "Play recording"
    assert elapsed != "00:00:00" and ui()["elapsed"].get("text") == elapsed
    tap("export")
    for _ in range(90):
        if ui()["export"].get("enabled") == "true":
            break
    transfer()
    tap("back")
    record()
    tap("stop")
    assert "stop" not in ui() and "export" in ui()
    shell("input", "keyevent", "BACK")
    assert "history" in ui() and "notes" not in ui()
    assert ".closed" in shell("run-as", PACKAGE, "ls", "files")
    print("Pause, call interruption, recovery, export and stop passed")


if __name__ == "__main__":
    main()
