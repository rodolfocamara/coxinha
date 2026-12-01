#!/usr/bin/env bash
# The quality matrix behind docs/research/2026-12-01-multilingual-asr-he-pt-es-en.md.
# Each step writes its own JSONL, so an interrupted run keeps finished steps.
set -euo pipefail
export BENCH=${BENCH:?set BENCH}
export THREADS=${THREADS:-8}
M=$BENCH/models C=$BENCH/clips
HERE=$(dirname "$0")
"$HERE/run-whisper.sh" "$M/ggml-large-v3-turbo.bin" "whole window@30"
"$HERE/run-whisper.sh" "$M/ggml-base.bin $M/ggml-large-v3-turbo.bin" "lid-only@10"
CLIPS="$C/he_1.wav $C/he_en_2.wav $C/en_he_3.wav" "$HERE/run-whisper.sh" "$M/ivrit-large-v3-turbo.bin" "fixed:he"
CLIPS="$C/pt_1.wav" LID=$M/ggml-base.bin "$HERE/run-whisper.sh" "$M/ivrit-large-v3-turbo.bin" "window@30"
