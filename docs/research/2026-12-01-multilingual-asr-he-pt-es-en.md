# Multilingual local ASR for Hebrew, Portuguese, Spanish and English

Date: 2026-12-01. Scope: local, CPU-only measurements on real meeting audio plus
primary-source checks of language coverage. No audio, clip or transcript left
the machine or entered git; only model weights were downloaded. No application
code was changed.

## Recommendation

1. Choose the language per window, per track, with a small Whisper model
   (`ggml-base`, 142 MB) restricted to `{pt, es, en, he}`. It agreed with
   large-v3-turbo on 50 of 56 ten-second windows at about a tenth of the cost.
   This replaces the marker-word guess in `live/language.rs`.
2. Keep the live Parakeet path for pt/en/es, but route by that language id:
   `pt` to Tagarela, `en` and `es` to multilingual Parakeet. Spanish must not go
   to Tagarela: today it comes out as Portuguese-looking "portunhol".
3. Do not show live text for `he` windows. Parakeet has no Hebrew and every
   Hebrew window becomes gibberish. Mark the span as pending and decode it after
   the meeting.
4. Add a post-meeting Hebrew pass: merge contiguous `he` windows into speaker
   turns of up to 30 s and decode them with **ivrit-ai whisper-large-v3-turbo**
   (Apache-2.0, ggml available) with the language fixed to `he`. Its Hebrew was
   the best measured. It must never see non-Hebrew audio: it writes Portuguese
   in Hebrew letters.
5. Never run one auto-detect per track (what `speech.rs` does with
   `set_language(None)`). On mixed clips this lost Hebrew completely in 2 of 3
   cases and translated Spanish into English.

Qwen3-ASR, SenseVoice and Canary do not list Hebrew and cannot be the answer
(see the table). Implementation needs a spec first; this note is the evidence.

## Setup

| Item | Value |
| --- | --- |
| CPU | Intel i7-12700H, 14 cores / 20 threads (`nproc` = 20), governor `powersave` |
| Load during runs | 15 to 45 (another session's `coxinha cli retranscribe`, azure-cli loops, a live recording) |
| Threads | 8 (see "Thread count"); one sweep with 20 discarded |
| Engine | `whisper-rs` 0.16 (bundled whisper.cpp), the binding `coxinha-core` uses; `use_gpu(false)` |
| Decoding | greedy, `best_of` 1, default params otherwise |
| Clips | 8 clips, 555 s, 16 kHz mono, from the three meetings with Hebrew speakers |
| Tools | `tools/asr-bench/` (see its README) |

Clips (`tools/asr-bench/clips.tsv`): `he_1` (60 s, Hebrew after 10 s of
English), `he_en_2` (90 s, Hebrew with English terms), `en_he_3` (60 s,
English then Hebrew, both tracks), `en_1` (70 s, English), `en_es_switch` (75 s,
English then Spanish), `es_1` (60 s, Argentine Spanish), `pt_1` (60 s, owner's
Portuguese), `pt_he_switch` (80 s, both tracks, Portuguese with remote voices).

### Thread count

With 20 threads on the loaded machine a 30 s English clip ran at RTF 6.1,
against 3.8 with 10 and 4.0 with 6: ggml's thread pool collapses when
oversubscribed. Coxinha should not use `nproc`; around the number of P-cores
(6 to 8) is the safer default. All numbers below use 8.

### How reliable the RTF numbers are

The machine was never quiet: load stayed between 15 and 45 and the governor
was `powersave` (1.6 to 2.4 GHz observed). Absolute RTF here is pessimistic
and not a statement about live viability on an idle machine. The comparison
runs (`run-rtf.sh`) were back to back on the same clip within minutes, so the
ratios between them are the useful part.

## Comparison

| Model | License | Hebrew support (source) | RTF, `he_1`, 8 thr, load 15-19 | Peak RSS | pt | es | en | he |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| whisper large-v3-turbo f16, one auto-detect per clip | MIT | Yes, `he` in Whisper's language list ([tokenizer.py](https://github.com/openai/whisper/blob/main/whisper/tokenizer.py)) | 1.74 | 1.97 GB | Good | Good when the clip is all Spanish; Spanish after English was translated into English and ended in a repetition loop | Good | Lost in 2 of 3 clips: detected `en`, Hebrew replaced by invented English |
| large-v3-turbo f16, LID per 30 s window with its own model | MIT | as above | 2.40 | 1.97 GB | Good | Good; a window mixing en/es labelled `en` translated its Spanish half | Good | Hebrew script in all 3 clips (75 to 92 % of letters), plausible and on topic, some wrong words, a "thank you" hallucinated at the end |
| large-v3-turbo f16, LID per 30 s window with `ggml-base` | MIT | as above | 1.52 | 2.28 GB | Same as above (base LID chose the same languages on pt/es clips) | as above | Good, except English inside a 30 s window chosen as `he` gets transliterated | as above |
| large-v3-turbo f16, LID per 10 s window with `ggml-base` | MIT | as above | 3.04 | 2.28 GB | not run | LID moved to `es` at the 50 s window (lid-only run); decode not run | The 10 s of English before Hebrew survive | Same quality as 30 s windows |
| large-v3-turbo q8_0, LID per 30 s window with `ggml-base` | MIT | as above | 1.06 | 1.57 GB | not run | not run | not run | Same text as f16 on `he_1` |
| **ivrit-ai whisper-large-v3-turbo** (ggml f16), language fixed `he` | Apache-2.0 ([card](https://huggingface.co/ivrit-ai/whisper-large-v3-turbo), [ggml](https://huggingface.co/ivrit-ai/whisper-large-v3-turbo-ggml)) | Yes, Hebrew fine-tune; card says language detection is degraded, set `he` | 1.43 | 1.97 GB | Unusable: Portuguese written in Hebrew letters | not run | Degraded inside Hebrew windows | Best: fixes words the base models got wrong (see below) |
| whisper large-v3 q5_0, language fixed `he` | MIT | as Whisper | 1.18 | 1.74 GB | not run | not run | English terms transliterated into Hebrew | No better than turbo; more transliteration |
| `ggml-base`, language id only, 10 s windows | MIT | as Whisper | 0.12 | 0.33 GB | `pt_1`: 6/6 `pt` | 1 of 6 `es` windows called `pt` (turbo did the same) | Correct | 50/56 windows agree with turbo LID |
| Qwen3-ASR-1.7B | Apache-2.0 | **No**: 30 languages, Hebrew absent ([card](https://huggingface.co/Qwen/Qwen3-ASR-1.7B)) | not measured | | | | | |
| SenseVoice Small | model license | **No**: zh, en, yue, ja, ko ([card](https://huggingface.co/FunAudioLLM/SenseVoiceSmall)) | not measured | | | | | |
| NVIDIA Canary-1b-v2 | CC-BY-4.0 | **No**: 25 European languages ([card](https://huggingface.co/nvidia/canary-1b-v2)) | not measured | | | | | |
| Parakeet TDT 0.6B v3 / Ultra (current live) | CC-BY-4.0 | **No**: same 25 European languages | not re-measured | | Tagarela pass | Routed to Tagarela today: portunhol | Good | Gibberish (the reported bug) |

Whole-matrix RTF over all 8 clips under load 15 to 45: turbo one-shot 1.54,
turbo with its own LID on 30 s windows 7.9 (the load peaked during that run),
`ggml-base` LID only 0.55, turbo LID only 5.4. Treat these as an upper bound.

### What costs what

- whisper.cpp always encodes 30 s of mel. A 10 s window costs about the same
  encoder work as a 30 s one, so 10 s windows roughly double the cost (3.04 vs
  1.52). `audio_ctx` can shrink the encoder for short windows; not measured.
- Language id is an extra encoder pass. With the decoding model it adds about
  60 % (2.40 vs 1.52); with `ggml-base` it costs 1.2 s per 10 s window at load
  18 (about a tenth of turbo's), and the two models agree on 50 of 56
  windows (89 %). The six disagreements were not adjudicated.
- q8_0 turbo gave the same text with 20 % less memory and was faster in this
  single comparison.

### How Hebrew was judged

Nobody on this run reads Hebrew fluently, so this is a weak judgement, not a
WER. Criteria: Hebrew script present; the words form Hebrew sentences rather
than transliterated noise; the content matches what the English and Portuguese
parts of the same meeting discuss (customer IDs, integration IDs, vehicles,
Brazil vs Argentina processes); and agreement between turbo, large-v3 and
ivrit-ai. Back-translation was done by the author of this note and is not
quoted here because it is meeting content. Two word-level examples show the
difference: where turbo and large-v3 wrote "רחבים" (wide), ivrit-ai wrote
"רכבים" (vehicles), which fits the sentence and the meeting; where turbo wrote
a non-word, ivrit-ai wrote "ברזיל" (Brazil). Every model sometimes ended a
Hebrew window with "תודה רבה" (thank you very much) that nobody said, a known
Whisper silence hallucination. A Hebrew reader should review the outputs in
`target/asr-bench/out` before this becomes a product decision.

## Design for Coxinha

### Language per window

- Run language id per track (`mic`, `output`) and per window. Mixing tracks
  hides the quieter side: in `pt_he_switch` the remote Hebrew under the owner's
  louder Portuguese was never detected.
- Restrict the argmax to the meeting's languages (default `pt, es, en, he`,
  editable later). Unrestricted, `ggml-base` also proposed `fr`, `ar`, `cy`,
  `el`, `pl` and `ja` on these clips.
- Use `ggml-base` for language id. The live path already holds two Parakeet
  models; a 142 MB extra model is affordable, a second 1.6 GB one is not.

### Live path (spec 0116)

| Window language | Decoder | Shown live |
| --- | --- | --- |
| `pt` | Tagarela (as today) | Yes |
| `en` | multilingual Parakeet (as today) | Yes |
| `es` | multilingual Parakeet, not Tagarela | Yes |
| `he` | none live | A pending marker, then the post-meeting text |

This also removes the reason the marker-word heuristic exists: gibberish with
no English markers is sent to Tagarela today, which is how Hebrew and Spanish
end up as Portuguese-looking text.

### Post-meeting pass (spec 0099)

- Final processing keeps reusing live words for `pt`, `en` and `es`.
- Contiguous `he` windows merge into spans, cut at speaker turns where
  diarization has them, at most 30 s each, and are decoded by ivrit-ai turbo
  with `set_language(Some("he"))`. The result replaces the pending marker.
- Spanish quality from multilingual Parakeet was not measured here. If it
  proves weak, the same pass can re-decode `es` spans with large-v3-turbo,
  which produced clean Spanish when the language was right.
- The manual `speech.rs` Whisper path should adopt the same windowed choice
  instead of one `set_language(None)` per track.
- Cost is bounded by the amount of Hebrew, not the meeting length. In the
  current transcripts the gibberish sits in short spans of meetings that run
  one to two hours; the exact share was not measured.

### Model footprint

`ggml-base` 142 MB plus ivrit-ai turbo 1.6 GB on disk (about 2 GB RSS while
it runs, unloaded after the pass). ivrit-ai publishes only f16 ggml; a local
q8_0 quantization should save memory as it did for turbo, but this was not
measured.

## Not measured, and why

- RTF on an idle machine: the box was shared the whole afternoon.
- Turbo with 10 s windows on all clips and the full large-v3 matrix: both runs
  hit the 2 h background limit under load; only the subsets above finished.
- ivrit-ai q8_0 and ivrit-ai on Spanish and English-only clips.
- Parakeet's Spanish without the Tagarela pass.
- Qwen3-ASR, SenseVoice and Canary: no Hebrew in their published languages,
  so measuring them cannot fix the problem.
- Hebrew WER: no reference transcript exists for these meetings.
