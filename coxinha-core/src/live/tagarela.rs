//! Tagarela (Parakeet TDT, pt-BR) on the transcribe.cpp runtime.
use super::{Asr, AsrFactory, AsrWord};
use anyhow::Result;
use std::path::PathBuf;
use transcribe_cpp::{
    Backend, Model, ModelOptions, RunOptions, Session, SessionOptions, TimestampKind,
};

/// Very short tails are padded with silence; the encoder needs a few frames.
const MIN_SAMPLES: usize = 16_000;

#[derive(Clone)]
pub struct TagarelaFactory {
    model_path: PathBuf,
    n_threads: u32,
}

impl TagarelaFactory {
    /// The model file is only read; the user's Handy copy is never modified.
    pub fn new(model_path: PathBuf, n_threads: u32) -> Self {
        Self {
            model_path,
            n_threads,
        }
    }

    fn open(&self, options: ModelOptions) -> Result<Box<dyn Asr>> {
        let model = Model::load_with(&self.model_path, &options)?;
        let session = model.session_with(&SessionOptions {
            n_threads: i32::try_from(self.n_threads)?,
            ..SessionOptions::default()
        })?;
        eprintln!("Local speech backend: {}", model.backend());
        Ok(Box::new(Tagarela { session }))
    }

    fn cpu(&self) -> Result<Box<dyn Asr>> {
        self.open(ModelOptions {
            backend: Backend::Cpu,
            device: None,
        })
    }
}

impl AsrFactory for TagarelaFactory {
    fn load(&self) -> Result<Box<dyn Asr>> {
        #[cfg(feature = "gpu-vulkan")]
        if crate::accelerator::enabled() {
            use transcribe_cpp::DeviceType;
            let candidates = transcribe_cpp::devices().into_iter().filter_map(|device| {
                if device.kind != "vulkan" {
                    return None;
                }
                match device.device_type {
                    DeviceType::Gpu => Some((device, false)),
                    DeviceType::Igpu => Some((device, true)),
                    _ => None,
                }
            });
            if let Some(device) = crate::accelerator::prefer_discrete(candidates) {
                let options = ModelOptions {
                    backend: Backend::Vulkan,
                    device: Some(device),
                };
                if let Ok(gpu) = self.open(options) {
                    let factory = self.clone();
                    return Ok(Box::new(RetryOnCpu {
                        engine: Some(gpu),
                        fallback: Some(Box::new(move || factory.cpu())),
                    }));
                }
                eprintln!("Local speech GPU setup failed, using CPU");
            }
        }
        self.cpu()
    }
}

#[cfg(any(feature = "gpu-vulkan", test))]
type CpuLoader = Box<dyn FnOnce() -> Result<Box<dyn Asr>> + Send>;

#[cfg(any(feature = "gpu-vulkan", test))]
struct RetryOnCpu {
    engine: Option<Box<dyn Asr>>,
    fallback: Option<CpuLoader>,
}

#[cfg(any(feature = "gpu-vulkan", test))]
impl Asr for RetryOnCpu {
    fn transcribe(&mut self, pcm16k: &[f32]) -> Result<Vec<AsrWord>> {
        let engine = self
            .engine
            .as_mut()
            .ok_or_else(|| anyhow::anyhow!("CPU fallback unavailable"))?;
        let result = engine.transcribe(pcm16k);
        if result.is_err() {
            if let Some(load) = self.fallback.take() {
                eprintln!("Local speech GPU decode failed, retrying on CPU");
                self.engine = None;
                return self.engine.insert(load()?).transcribe(pcm16k);
            }
        }
        result
    }
}

struct Tagarela {
    session: Session,
}

impl Asr for Tagarela {
    fn transcribe(&mut self, pcm16k: &[f32]) -> Result<Vec<AsrWord>> {
        let mut padded;
        let pcm = if pcm16k.len() < MIN_SAMPLES {
            padded = pcm16k.to_vec();
            padded.resize(MIN_SAMPLES, 0.0);
            &padded[..]
        } else {
            pcm16k
        };
        let transcript = self.session.run(
            pcm,
            &RunOptions {
                timestamps: TimestampKind::Word,
                ..RunOptions::default()
            },
        )?;
        let ms = |t: i64| u32::try_from(t.max(0)).unwrap_or(u32::MAX);
        Ok(transcript
            .words
            .into_iter()
            .map(|w| AsrWord {
                t0_ms: ms(w.t0_ms),
                t1_ms: ms(w.t1_ms),
                text: w.text,
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gpu_failure_replays_the_same_window_and_keeps_cpu() -> Result<()> {
        struct Fake(bool);
        impl Asr for Fake {
            fn transcribe(&mut self, samples: &[f32]) -> Result<Vec<AsrWord>> {
                if !self.0 {
                    anyhow::bail!("GPU failed");
                }
                Ok(vec![AsrWord {
                    t0_ms: 0,
                    t1_ms: samples.len() as u32,
                    text: "test".into(),
                }])
            }
        }
        let mut runner = RetryOnCpu {
            engine: Some(Box::new(Fake(false))),
            fallback: Some(Box::new(|| Ok(Box::new(Fake(true))))),
        };
        assert_eq!(runner.transcribe(&[0.5; 32])?[0].t1_ms, 32);
        assert!(runner.fallback.is_none());
        assert_eq!(runner.transcribe(&[0.1; 64])?[0].t1_ms, 64);
        Ok(())
    }

    /// Manual: `cargo test -p coxinha-core --features stt-tagarela -- --ignored tagarela`.
    /// Loads the user's Handy model read-only and runs a tone and silence.
    #[test]
    #[ignore = "needs the local Tagarela model file"]
    fn tagarela_loads_and_runs_on_synthetic_audio() -> Result<()> {
        let path = std::env::var_os("COXINHA_TAGARELA_MODEL")
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME").map(|home| {
                    PathBuf::from(home)
                        .join(".local/share/com.pais.handy/models/parakeet-v3-ptbr-tagarela-matched-q8.gguf")
                })
            })
            .expect("model path");
        let mut asr = TagarelaFactory::new(path, 4).load()?;
        if let Some(wav) = std::env::var_os("COXINHA_SYNTHETIC_WAV") {
            let samples = crate::speech::track_16k(std::path::Path::new(&wav))?;
            // The live worker keeps a session across consecutive windows.
            for window in 1..=3 {
                let start = std::time::Instant::now();
                let words = asr.transcribe(&samples)?;
                assert!(!words.is_empty());
                assert!(words.iter().all(|w| w.t0_ms <= w.t1_ms));
                eprintln!(
                    "window {window}: {} words, elapsed {:?}",
                    words.len(),
                    start.elapsed()
                );
            }
        }
        let tone: Vec<f32> = (0..32_000)
            .map(|n| 0.1 * (2.0 * std::f32::consts::PI * 440.0 * n as f32 / 16_000.0).sin())
            .collect();
        let words = asr.transcribe(&tone)?;
        assert!(words.iter().all(|w| w.t0_ms <= w.t1_ms && w.t1_ms <= 2_000));
        asr.transcribe(&[0.0; 8_000])?;
        Ok(())
    }
}
