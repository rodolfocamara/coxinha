# ASR bench (multilingual, local only)

Repeatable measurements behind
`docs/research/2026-12-01-multilingual-asr-he-pt-es-en.md`. Everything runs on
this machine; model weights are downloaded, nothing is uploaded. Audio, clips
and outputs live under `target/asr-bench/` (gitignored) and must never be
committed.

| File | Purpose |
| --- | --- |
| `setup.sh` | Downloads the ggml weights (sha256-checked) and builds `whisper-bench` |
| `whisper-bench/` | Standalone Rust bin on `whisper-rs` 0.16, the binding `coxinha-core` uses |
| `clips.tsv`, `make-clips.sh` | Clip list and cutter (16 kHz mono PCM16, read-only on the library) |
| `run-whisper.sh` | One model x mode sweep over clips, one JSONL per run |
| `run-matrix.sh` | The quality matrix used in the report |
| `run-rtf.sh` | Back-to-back RTF comparison on one clip |
| `summarize.py` | Table of RTF, peak RSS, chosen languages and Hebrew-script share |

```sh
export BENCH=$PWD/target/asr-bench
tools/asr-bench/setup.sh
LIBRARY=<meeting-library> OUT=$BENCH/clips tools/asr-bench/make-clips.sh
tools/asr-bench/run-matrix.sh
tools/asr-bench/run-rtf.sh
python3 -I tools/asr-bench/summarize.py $BENCH/out --text
```

`whisper-bench` modes:

- `whole`: one `full()` call with `set_language(None)`, as `speech.rs` does today.
- `window`: per window, `lang_detect` restricted to `--langs` (default
  `pt,es,en,he`), then `full()` with that language.
- `window-free`: as `window`, unrestricted argmax.
- `lid-only`: per-window language id without decoding.
- `fixed:xx`: one `full()` with a fixed language.

`--lid-model` runs language id with a second (small) model; `--window` sets
the window in seconds; `THREADS` defaults to `nproc` in `run-whisper.sh` and to
8 in the matrix scripts.
