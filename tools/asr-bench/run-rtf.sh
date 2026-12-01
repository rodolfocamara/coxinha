#!/usr/bin/env bash
# Short RTF comparison on one clip, run back to back while the machine is quiet.
set -euo pipefail
export BENCH=${BENCH:?set BENCH}
export THREADS=${THREADS:-8}
M=$BENCH/models
export CLIPS=${CLIPS:-$BENCH/clips/he_1.wav}
OUT=$BENCH/out-rtf
mkdir -p "$OUT"
run() { tag=$1; shift; "$BENCH/cargo/release/whisper-bench" --threads "$THREADS" "$@" $CLIPS > "$OUT/$tag.jsonl" 2>/dev/null; echo "$tag $(cut -d' ' -f1 /proc/loadavg)"; }
run turbo-whole --model "$M/ggml-large-v3-turbo.bin" --mode whole
run turbo-win30 --model "$M/ggml-large-v3-turbo.bin" --mode window --window 30
run turbo-win30-baselid --model "$M/ggml-large-v3-turbo.bin" --mode window --window 30 --lid-model "$M/ggml-base.bin"
run turbo-win10-baselid --model "$M/ggml-large-v3-turbo.bin" --mode window --window 10 --lid-model "$M/ggml-base.bin"
run turbo-q8-win30-baselid --model "$M/ggml-large-v3-turbo-q8_0.bin" --mode window --window 30 --lid-model "$M/ggml-base.bin"
run ivrit-fixed-he --model "$M/ivrit-large-v3-turbo.bin" --mode fixed:he
run large-v3-q5-fixed-he --model "$M/ggml-large-v3-q5_0.bin" --mode fixed:he
run base-lid-only10 --model "$M/ggml-base.bin" --mode lid-only --window 10
