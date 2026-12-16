//! Local meeting domain. No desktop runtime or implicit network access.
#[cfg(feature = "stt-whisper")]
mod accelerator;
pub mod artifacts;
pub mod capture;
pub mod identity;
pub mod jobs;
pub mod live;
pub mod processing;
pub mod retranscribe;
pub mod speech;
pub mod store;
#[cfg(feature = "stt-whisper")]
pub mod whisper;

pub mod recognition;

pub mod curation;
