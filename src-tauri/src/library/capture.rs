use super::*;

/// Spec 0118: a 1 s microphone peak above this is the owner speaking.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
const SPEECH_PEAK: f32 = 0.08;

#[cfg(target_os = "linux")]
pub(crate) mod recorder;

#[cfg(target_os = "linux")]
pub(super) struct Active {
    pub(super) id: String,
    pub(super) paused: bool,
    pub(super) reattached: bool,
    pub(super) snapshot: Value,
    checkpoint: Instant,
    polled: Instant,
}
#[cfg(target_os = "linux")]
impl Active {
    fn new(id: String, snapshot: Value, reattached: bool) -> anyhow::Result<Self> {
        anyhow::ensure!(snapshot["meetingId"] == id, "unexpected recorder identity");
        let paused = snapshot["paused"]
            .as_bool()
            .ok_or_else(|| anyhow::anyhow!("invalid recorder state"))?;
        Ok(Self {
            id,
            paused,
            reattached,
            snapshot,
            checkpoint: Instant::now(),
            polled: Instant::now(),
        })
    }
    pub(super) fn reconnect(store: &Store) -> anyhow::Result<Option<Self>> {
        if coxinha_core::capture::writer_lock(&store.root)?.is_some() {
            return Ok(None);
        }
        let status = recorder::request(&store.root, recorder::STATUS)?;
        let id = store
            .recording_id()?
            .ok_or_else(|| anyhow::anyhow!("recorder has no reserved meeting"))?;
        Ok(Some(Self::new(id, status, true)?))
    }
    pub(super) fn status(&self, root: &std::path::Path) -> Value {
        let mut status = self.snapshot.clone();
        status["storage"] = recording_storage::snapshot(root, &self.id, None);
        status
    }
    pub(super) fn refresh(&mut self, root: &std::path::Path, cmd: u8) -> anyhow::Result<()> {
        let status = recorder::request(root, cmd)?;
        anyhow::ensure!(status["meetingId"] == self.id, "recorder changed");
        self.paused = status["paused"]
            .as_bool()
            .ok_or_else(|| anyhow::anyhow!("invalid recorder state"))?;
        self.snapshot = status;
        self.polled = Instant::now();
        Ok(())
    }
    fn finish(&self, store: &Store, interrupted: bool) -> anyhow::Result<CaptureManifest> {
        let cmd = if interrupted {
            recorder::INTERRUPT
        } else {
            recorder::STOP
        };
        let manifest: CaptureManifest =
            serde_json::from_value(recorder::request(&store.root, cmd)?)?;
        anyhow::ensure!(
            manifest.meeting == self.id,
            "unexpected finalized recording"
        );
        store.commit_recording(&manifest)?;
        Ok(manifest)
    }
}

/// Latest block peak per track (mic, output) and the last microphone speech.
#[derive(Default)]
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
struct Meters {
    peaks: [f32; 2],
    last: [Option<Instant>; 2],
    speech: Option<Instant>,
    output_sound: Option<Instant>,
}
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
impl Meters {
    fn record(&mut self, track: usize, peak: f32, now: Instant) {
        self.peaks[track] = peak;
        self.last[track] = Some(now);
        if track == 1 && peak >= 0.01 {
            self.output_sound = Some(now);
        }
        if track == 0 && peak > SPEECH_PEAK {
            self.speech = Some(now);
        }
    }
    fn json(&self, track: usize, now: Instant) -> Value {
        let fresh = self.last[track].is_some_and(|t| millis(now, t) < 300);
        json!({"peak": if fresh { self.peaks[track] } else { 0.0 },
            "lastBlockMs": self.last[track].map(|t| millis(now, t)), "error": null})
    }
}
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn millis(now: Instant, then: Instant) -> u64 {
    now.saturating_duration_since(then).as_millis() as u64
}

impl Worker {
    #[cfg(target_os = "linux")]
    pub(super) fn pump_capture(&mut self) {
        let Some(a) = self.active.as_mut() else {
            return;
        };
        if a.polled.elapsed().as_millis() < 100 {
            return;
        }
        if let Err(e) = a.refresh(&self.root, recorder::STATUS) {
            self.error = Some(format!("recorder unavailable: {e}"));
            if matches!(coxinha_core::capture::writer_lock(&self.root), Ok(Some(_))) {
                self.live
                    .ended(&a.id, coxinha_core::live::EndState::Interrupted);
                self.active = None;
                watch::reconcile_orphans(&self.store);
            }
            return;
        }
        if self
            .error
            .as_deref()
            .is_some_and(|e| e.starts_with("recorder unavailable:"))
        {
            self.error = None;
        }
        if a.checkpoint.elapsed().as_secs() >= 1 {
            self.live.committed(&a.id);
            a.checkpoint = Instant::now();
        }
    }
    pub(super) fn capture_action(&mut self, action: Action) -> anyhow::Result<Value> {
        match action {
            Action::Start {
                session,
                title,
                mic,
                output,
            } => {
                #[cfg(target_os = "linux")]
                {
                    anyhow::ensure!(self.active.is_none(), "capture already active");
                    anyhow::ensure!(title.trim().len() <= 500, "title exceeds 500 bytes");
                    // Validate devices before creating a durable meeting.
                    let sources = coxinha_core::capture::list_sources()?;
                    anyhow::ensure!(
                        sources.iter().any(|s| s.name == mic && !s.monitor)
                            && sources.iter().any(|s| s.name == output && s.monitor),
                        "select an explicit input and distinct output monitor"
                    );
                    self.yield_processing();
                    let id = match session {
                        Some(session) => self
                            .store
                            .create_meeting_for_session(&session, title.trim())?,
                        None => self.store.create_meeting(title.trim())?,
                    };
                    let status = match recorder::launch(&self.store, &id, &mic, &output) {
                        Ok(status) => status,
                        Err(e) => {
                            self.error = Some(format!("recorder start failed: {e}"));
                            self.active = Active::reconnect(&self.store)?;
                            if self.active.is_none() {
                                watch::reconcile_orphans(&self.store);
                            }
                            return Err(e);
                        }
                    };
                    self.active = Some(Active::new(id.clone(), status, false)?);
                    self.error = None;
                    self.live.capture_started(&self.root, &id);
                    Ok(self.status())
                }
                #[cfg(not(target_os = "linux"))]
                {
                    let _ = (session, title, mic, output);
                    anyhow::bail!("capture adapter unavailable on this platform")
                }
            }
            Action::Pause(paused) => {
                #[cfg(target_os = "linux")]
                {
                    let a = self
                        .active
                        .as_mut()
                        .ok_or_else(|| anyhow::anyhow!("no active capture"))?;
                    if a.paused != paused {
                        a.refresh(
                            &self.root,
                            if paused {
                                recorder::PAUSE
                            } else {
                                recorder::RESUME
                            },
                        )?;
                    }
                    Ok(self.status())
                }
                #[cfg(not(target_os = "linux"))]
                {
                    let _ = paused;
                    anyhow::bail!("capture adapter unavailable")
                }
            }
            #[cfg(target_os = "linux")]
            Action::Keep(meeting) => {
                if let Some(a) = self.active.as_mut().filter(|a| a.id == meeting) {
                    a.refresh(&self.root, recorder::KEEP)?;
                }
                Ok(Value::Null)
            }
            #[cfg(target_os = "linux")]
            Action::Detach => {
                anyhow::ensure!(self.finalization_failed.is_none(), "unresolved recording");
                self.interrupt_processing()?;
                if let Some(a) = self.active.as_mut() {
                    a.refresh(&self.root, recorder::STATUS)?;
                }
                self.live.shutdown();
                Ok(self.status())
            }
            Action::Shutdown { allow_interrupted } => {
                if allow_interrupted {
                    #[cfg(target_os = "linux")]
                    let had_capture = self.active.is_some();
                    #[cfg(not(target_os = "linux"))]
                    let had_capture = false;
                    let capture_failed = self.finish(true).is_err()
                        || self.finalization_failed.is_some()
                        || had_capture;
                    // Do not acknowledge library shutdown while an inference thread
                    // remains alive. ADR 0020 may still explicitly exit the process.
                    self.interrupt_processing()?;
                    self.live.shutdown();
                    let processing_failed = false;
                    return Ok(
                        json!({"captureRecoveryRequired":capture_failed,"processingRecoveryRequired":processing_failed}),
                    );
                }
                anyhow::ensure!(
                    self.finalization_failed.is_none(),
                    "capture finalization failed; recover recording before exit"
                );
                self.finish(false)?;
                self.interrupt_processing()?;
                self.live.shutdown();
                Ok(self.status())
            }
            Action::Stop => {
                self.finish(false)?;
                Ok(self.status())
            }
            _ => unreachable!("non-capture action dispatched to capture worker"),
        }
    }
}

impl Worker {
    pub(super) fn finish(&mut self, interrupted: bool) -> anyhow::Result<()> {
        #[cfg(target_os = "linux")]
        if let Some(a) = self.active.take() {
            let result = a.finish(&self.store, interrupted);
            if result.is_err()
                && !matches!(coxinha_core::capture::writer_lock(&self.root), Ok(Some(_)))
            {
                self.active = Some(a);
                anyhow::bail!("recorder still owns the audio, retry stop");
            }
            // B1: every outcome is terminal for the live worker.
            let end = match &result {
                Ok(m) if m.state == "interrupted" => coxinha_core::live::EndState::Interrupted,
                Ok(_) => coxinha_core::live::EndState::Finished,
                Err(_) => coxinha_core::live::EndState::Failed,
            };
            self.live.ended(&a.id, end);
            if result.is_ok() {
                // Spec 0115 P4: an unscheduled recording shows its real span.
                let now = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();
                if let Err(error) = self.store.date_unscheduled(&a.id, &now) {
                    tracing::warn!("recording kept no agenda time: {error:#}");
                }
            }
            match result {
                Ok(m) if m.state == "interrupted" => {
                    self.error = Some("capture interrupted; inspect recording details".into());
                    if !interrupted {
                        self.finalization_failed = Some(a.id);
                        anyhow::bail!("capture interrupted; recover recording before exiting");
                    }
                }
                Err(e) => {
                    self.finalization_failed = Some(a.id);
                    self.error =
                        Some("capture finalization failed; explicit recovery required".into());
                    return Err(e);
                }
                _ => {}
            }
        }
        #[cfg(not(target_os = "linux"))]
        let _ = interrupted;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn output_sound_survives_meter_expiry_without_changing_mic_speech() {
        let t = Instant::now();
        let mut meters = Meters::default();
        meters.record(1, 0.009, t);
        assert!(meters.output_sound.is_none());
        meters.record(1, 0.01, t);
        meters.record(1, 0.0, t + std::time::Duration::from_secs(1));
        assert_eq!(meters.output_sound, Some(t));
        assert!(meters.speech.is_none());
        assert_eq!(
            meters.json(1, t + std::time::Duration::from_secs(3))["peak"],
            0.0
        );
    }
    #[test]
    fn only_a_microphone_peak_above_the_floor_counts_as_speech() {
        let t = Instant::now();
        let mut meters = Meters::default();
        meters.record(0, 0.03, t);
        meters.record(1, 0.9, t);
        assert_eq!(meters.speech, None);
        meters.record(0, 0.08, t);
        assert_eq!(meters.speech, None);
        let spoke = t + std::time::Duration::from_secs(2);
        meters.record(0, 0.2, spoke);
        meters.record(0, 0.01, spoke + std::time::Duration::from_secs(5));
        assert_eq!(meters.speech, Some(spoke));
        let json = meters.json(0, spoke + std::time::Duration::from_secs(6));
        assert_eq!(json["peak"], 0.0);
        assert_eq!(json["lastBlockMs"], 1000);
    }
}
