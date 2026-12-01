#!/usr/bin/env bash
# Cuts 16 kHz mono PCM16 clips from a Coxinha meeting library. Reads only.
# Usage: LIBRARY=<meeting-library> OUT=<clips dir> ./make-clips.sh [clips.tsv]
set -euo pipefail
LIBRARY=${LIBRARY:?set LIBRARY to the meeting-library root}
OUT=${OUT:-$(git rev-parse --show-toplevel)/target/asr-bench/clips}
TSV=${1:-$(dirname "$0")/clips.tsv}
mkdir -p "$OUT"
grep -v '^#' "$TSV" | while IFS=$'\t' read -r name _ meeting track start dur; do
  raw="$LIBRARY/raw/$meeting"
  case $track in
    mic|output) ffmpeg -nostdin -v error -y -ss "$start" -t "$dur" -i "$raw/$track.wav" -ac 1 -ar 16000 -c:a pcm_s16le "$OUT/$name.wav" ;;
    mix) ffmpeg -nostdin -v error -y -ss "$start" -t "$dur" -i "$raw/mic.wav" -ss "$start" -t "$dur" -i "$raw/output.wav" \
           -filter_complex amix=inputs=2:normalize=0 -ac 1 -ar 16000 -c:a pcm_s16le "$OUT/$name.wav" ;;
  esac
  echo "$OUT/$name.wav"
done
