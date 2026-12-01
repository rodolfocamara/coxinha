#!/usr/bin/env bash
# Downloads the benchmarked model weights (download only) and builds whisper-bench.
# Usage: BENCH=<work dir, e.g. target/asr-bench> ./setup.sh
set -euo pipefail
BENCH=${BENCH:-$(git rev-parse --show-toplevel)/target/asr-bench}
HERE=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$BENCH/models" "$BENCH/clips" "$BENCH/out"
fetch() { # url file sha256
  if [[ ! -f "$BENCH/models/$2" ]]; then
    curl -L --fail -o "$BENCH/models/$2.part" "$1"
    mv "$BENCH/models/$2.part" "$BENCH/models/$2"
  fi
  echo "$3  $BENCH/models/$2" | sha256sum -c -
}
HF=https://huggingface.co
fetch $HF/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-turbo.bin ggml-large-v3-turbo.bin 1fc70f774d38eb169993ac391eea357ef47c88757ef72ee5943879b7e8e2bc69
fetch $HF/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-turbo-q8_0.bin ggml-large-v3-turbo-q8_0.bin 317eb69c11673c9de1e1f0d459b253999804ec71ac4c23c17ecf5fbe24e259a1
fetch $HF/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-q5_0.bin ggml-large-v3-q5_0.bin d75795ecff3f83b5faa89d1900604ad8c780abd5739fae406de19f23ecd98ad1
fetch $HF/ggerganov/whisper.cpp/resolve/main/ggml-base.bin ggml-base.bin 60ed5bc3dd14eea856493d334349b405782ddcaf0028d4b5df4088345fba2efe
fetch $HF/ivrit-ai/whisper-large-v3-turbo-ggml/resolve/main/ggml-model.bin ivrit-large-v3-turbo.bin c8090411113357097bfafc2b8e228ec1639fa7f5fe4ecb5d054ac0ccef8641b1
CARGO_TARGET_DIR="$BENCH/cargo" cargo build --release --manifest-path "$HERE/whisper-bench/Cargo.toml"
