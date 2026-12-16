"""Speech runtime packaging tests without compilers or driver dependencies."""
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import build_release as release


class NativeLibraries(unittest.TestCase):
    @patch("build_release.collect")
    @patch("build_release.build_binary")
    @patch("build_release.run")
    def test_linux_defaults_to_vulkan_and_cpu_builds_remain_available(self, run, build, collect):
        for args, accelerated in [
            (["--platform", "linux"], True),
            (["--platform", "linux", "--features", release.DEFAULT_FEATURES], False),
            (["--platform", "windows", "--features", "full-release"], False),
        ]:
            with self.subTest(args=args), patch.object(release.sys, "argv", ["build", *args]):
                release.main()
                features = build.call_args.args[0]
                self.assertEqual("vulkan" in features.split(), accelerated)
                self.assertIn("tauri/custom-protocol", features.split())
                collect.assert_called_with(args[1], build.return_value, features)
                self.assertIn(features, run.call_args.args)

    @patch("build_release.subprocess.run")
    def test_uses_exact_cargo_output_on_cached_builds(self, run):
        run.return_value.stdout = b"\n".join(json.dumps(event).encode() for event in (
            {"reason": "compiler-artifact"},
            {"reason": "build-script-executed", "package_id": "other", "out_dir": "other"},
            {"reason": "build-script-executed", "package_id": "registry#transcribe-cpp-sys@1",
             "out_dir": "selected"},
        ))
        self.assertEqual(release.build_binary("full-release vulkan"), Path("selected"))

    def test_vulkan_bundle_requires_and_copies_shared_backend(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            binaries = root / "bin"
            binaries.mkdir()
            (binaries / "transcribe.dll").write_bytes(b"test")
            with patch.object(release, "NATIVE", root / "bundle"), patch.object(
                release, "vc_runtime", return_value=[]
            ):
                with self.assertRaisesRegex(SystemExit, "Vulkan"):
                    release.collect("windows", root, "full-release vulkan")
                (binaries / "ggml-vulkan.dll").write_bytes(b"synthetic")
                release.collect("windows", root, "full-release vulkan")
                self.assertEqual((release.NATIVE / "ggml-vulkan.dll").read_bytes(), b"synthetic")

    @unittest.skipIf(release.sys.platform == "win32", "Linux soname links")
    def test_uses_soname_for_linux_loader(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            lib = root / "lib"
            lib.mkdir()
            (lib / "libggml-vulkan.so").symlink_to("libggml-vulkan.so.0")
            (lib / "libggml-vulkan.so.0").write_bytes(b"synthetic")
            self.assertEqual(release.native_libraries("linux", root), [lib / "libggml-vulkan.so.0"])


if __name__ == "__main__":
    unittest.main()
