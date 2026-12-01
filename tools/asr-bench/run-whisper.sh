#!/usr/bin/env bash
# Runs whisper-bench over the clips for each model x mode. Writes JSONL (peak RSS is in each line).
# Env: THREADS, CLIPS (glob), LID (small model used only for language id).
# Usage: BENCH=<asr-bench dir> ./run-whisper.sh "<model.bin> ..." "<mode[@window]> ..."
set -euo pipefail
BENCH=${BENCH:?set BENCH to the asr-bench work dir}
BIN=${BIN:-$BENCH/cargo/release/whisper-bench}
THREADS=${THREADS:-$(nproc)}
CLIPS=${CLIPS:-$BENCH/clips/*.wav}
LID=${LID:+--lid-model $LID}
mkdir -p "$BENCH/out"
for model in $1; do
  for spec in $2; do
    mode=${spec%@*}; window=10; [[ $spec == *@* ]] && window=${spec#*@}
    tag="$(basename "$model" .bin)__${mode/:/-}_${window}s_t$THREADS${LID:+_lid-$(basename "${LID#--lid-model }" .bin)}"
    "$BIN" --model "$model" --threads "$THREADS" --mode "$mode" --window "$window" $LID \
      $CLIPS > "$BENCH/out/$tag.jsonl" 2> "$BENCH/out/$tag.log"
    echo "$tag done"
  done
done
