#!/usr/bin/env python3
"""Build the release installers with everything the app loads at runtime.

1. Fetch the speaker models (spec 0099).
2. Build the frontend and the binary, which also builds transcribe.cpp as a
   shared library when Tagarela is on (`stt-tagarela-shared`).
3. Copy those libraries, and on Windows the Visual C++ runtime the binaries
   import, into src-tauri/resources/native/, which `tauri.release.conf.json`
   ships next to the binary: the exe folder on Windows, usr/lib/Coxinha (the
   binary's runpath) on Linux.
4. Bundle with `tauri build`, which reuses the dependencies built in step 2.

Usage: python scripts/build_release.py [--platform linux|windows]
       [--features "..."] [-- extra tauri build args]
"""
import argparse
import json
import pathlib
import shutil
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
NATIVE = ROOT / "src-tauri" / "resources" / "native"
DEFAULT_FEATURES = "local-processing stt-tagarela-shared"


def run(*args: str) -> None:
    print("+", " ".join(args), flush=True)
    subprocess.run(args, cwd=ROOT, check=True, shell=sys.platform == "win32")


def build_binary(features: str) -> pathlib.Path | None:
    # Cargo reports the exact native output even on cache hits. A newer
    # directory can belong to a different build (CPU vs Vulkan).
    cmd = ["cargo", "build", "--release", "-p", "coxinha", "--features",
           features, "--message-format=json-render-diagnostics"]
    build = subprocess.run(cmd, cwd=ROOT, check=True, stdout=subprocess.PIPE)
    for line in build.stdout.splitlines():
        event = json.loads(line)
        if (event["reason"] == "build-script-executed"
                and "transcribe-cpp-sys" in event["package_id"]):
            return pathlib.Path(event["out_dir"])
    return None


def native_libraries(platform: str, out: pathlib.Path) -> list[pathlib.Path]:
    if platform == "windows":
        return sorted({p for d in ("bin", "lib") for p in (out / d).glob("*.dll")})
    # Use the soname the dynamic loader requests.
    return sorted(link.parent / link.readlink().name
                  for link in (out / "lib").glob("lib*.so") if link.is_symlink())


def vc_runtime() -> list[pathlib.Path]:
    """The Visual C++ runtime the DLLs import, from the Visual Studio redist.

    A clean Windows lacks MSVCP140/VCRUNTIME140; Microsoft allows shipping
    them next to the executable (app-local deployment).
    """
    names = ("msvcp140.dll", "vcruntime140.dll", "vcruntime140_1.dll")
    roots = [pathlib.Path("C:/Program Files/Microsoft Visual Studio"),
             pathlib.Path("C:/Program Files (x86)/Microsoft Visual Studio")]
    for root in roots:
        for crt in sorted(root.glob("*/*/VC/Redist/MSVC/*/x64/Microsoft.VC*.CRT"), reverse=True):
            found = [crt / name for name in names]
            if all(path.is_file() for path in found):
                return found
    sys.exit("Visual C++ runtime not found in the Visual Studio redist folder")


def collect(platform: str, out: pathlib.Path | None, features: str) -> None:
    requested = set(features.replace(",", " ").split())
    libraries = native_libraries(platform, out) if out else []
    if requested.intersection({"full-release", "stt-tagarela-shared"}):
        if not any("transcribe" in p.name for p in libraries):
            sys.exit("Missing shared transcription library")
        if "vulkan" in requested and not any("ggml-vulkan" in p.name for p in libraries):
            sys.exit("Missing Vulkan speech backend")
    shutil.rmtree(NATIVE, ignore_errors=True)
    NATIVE.mkdir(parents=True)
    if platform == "windows":
        libraries += vc_runtime()
    for library in libraries:
        target = NATIVE / library.name
        shutil.copyfile(library, target)
        target.chmod(0o755)
        print(f"ok {library.name}")
    if not libraries:
        # The bundle glob must match something; an unused marker is harmless.
        (NATIVE / "NO_NATIVE_LIBRARIES").write_text("built without stt-tagarela-shared\n")


def main() -> None:
    parser = argparse.ArgumentParser()
    default = "windows" if sys.platform == "win32" else "linux"
    parser.add_argument("--platform", choices=["linux", "windows"], default=default)
    parser.add_argument("--features")
    parser.add_argument("tauri_args", nargs="*")
    args = parser.parse_args()
    run(sys.executable, "scripts/fetch_speech_models.py", "--platform", args.platform)
    run("pnpm", "build")
    # Match Tauri's release features so this binary embeds dist/ too.
    defaults = DEFAULT_FEATURES + (" vulkan" if args.platform == "linux" else "")
    features = f"{args.features if args.features is not None else defaults} tauri/custom-protocol".strip()
    collect(args.platform, build_binary(features), features)
    run(
        "pnpm", "tauri", "build",
        "--features", features,
        "--config", "src-tauri/tauri.release.conf.json",
        *args.tauri_args,
    )


if __name__ == "__main__":
    main()
