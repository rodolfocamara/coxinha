# 0144 Local GPU transcription

Accelerate speech recognition on the desktop for imported and recorded
meetings. A Vulkan build prefers a discrete GPU, then integrated graphics,
then CPU. Keep the portable CPU build and allow an explicit CPU override.
No network, new model, storage change or phone dependency is required.

## Acceptance

- The desktop backlog and live recognizers use the selected device for
  Parakeet and Tagarela. Whisper final processing uses the same preference
  in its own runtime. Keep speaker separation on CPU.
- If GPU setup or decoding returns an error, drop the failed attempt and
  retry the same audio once on CPU. Never retry cancellation or append
  partial or duplicate words. CPU errors stay visible.
- Keep existing model validation, timestamps, language routing, corrections,
  summary settings and publication rules. Never reprocess a saved meeting
  merely because the hardware changed.
- Exercise selection, cancellation and fallback without hardware. Validate
  accelerated and forced CPU builds with synthetic speech in isolation and
  check the actual backend on a hybrid machine. Package matching libraries.

## Build and verification

The Linux release script enables `vulkan`. Install the Vulkan loader, driver,
development headers, glslc and SPIR-V headers on the build machine. For
a portable build, pass `--features "local-processing stt-tagarela-shared"`.
Windows installers remain CPU-only by default. A Vulkan binary needs the
loader at startup even when no compatible device is present.

Set `COXINHA_SPEECH_CPU=1` before starting the process to bypass GPU
selection. Omit it for automatic selection. The existing re-transcription
command still accepts `--cpu` and an explicit GPU ordinal.

1. Run `cargo test --release -p coxinha-core --lib --features
   "local-processing stt-tagarela-shared gpu-vulkan"`. Make the shared
   transcribe.cpp libraries available to the loader.
2. Set `COXINHA_TAGARELA_MODEL` to a local model and
   `COXINHA_SYNTHETIC_WAV` to a short, mono PCM16 48 kHz speech fixture.
   Repeat with `-- --ignored tagarela_loads --nocapture`. Check the backend,
   words and timestamps. Repeat with the CPU override.
3. Build `coxinha-meetings` with the same features. Import the same fixture
   into two separate temporary libraries with `import-audio`. Use `process`
   with the same local Whisper config in each. Compare the backend logs,
   elapsed time and nonempty timestamped output for automatic and forced CPU
   runs. Do not benchmark a cached meeting.
