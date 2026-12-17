"""Run the synthetic delivery probe in an isolated emulator after smoke.py."""
import os
from pathlib import Path
import subprocess
import tempfile

from smoke import PACKAGE, SERIAL, adb, shell

if not SERIAL.startswith("emulator-") or shell("getprop", "ro.kernel.qemu") != "1":
    raise SystemExit("Use a dedicated emulator")

adb("install", "-r", "android/build/outputs/apk/androidTest/debug/CoxinhaRecorder-debug-androidTest.apk")
result = shell("am", "instrument", "-w", PACKAGE + ".test/" + PACKAGE + ".DeliveryProbe")
assert "delivery passed" in result, result
print("Encrypted staging, Wi-Fi job, interrupted upload, resume and receipt passed")
with tempfile.TemporaryDirectory() as directory:
    for suffix in ["cxr", "name"]:
        file = "delivery." + suffix
        with (Path(directory) / file).open("wb") as target:
            subprocess.run(["adb", "-s", SERIAL, "exec-out", "run-as", PACKAGE, "cat", "cache/" + file],
                           stdout=target, check=True)
    subprocess.run(["cargo", "test", "-p", "coxinha", "--lib", "recorder_transfer::tests::emulator",
                    "--", "--ignored"], env={**os.environ, "RECORDER_TEST_DIR": directory}, check=True)
