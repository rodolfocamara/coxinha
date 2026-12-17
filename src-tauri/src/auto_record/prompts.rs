//! One backend owner for call-end and remote-silence prompts.
use super::policy::{Capture, Follow, Settings};
use serde::Serialize;
use shared::ActiveCall;
use specta::Type;
use std::time::{Duration, Instant};

const SILENCE: Duration = Duration::from_secs(120);

#[derive(Clone, Debug, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Prompt {
    pub meeting_id: String,
    pub call: ActiveCall,
    pub reason: Reason,
}
#[derive(Clone, Debug, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Reason {
    Call,
    Silence,
}
#[derive(Default)]
pub struct Prompts {
    pub current: Option<Prompt>,
    meeting: Option<String>,
    quiet_since: Option<Instant>,
    end_announced: bool,
}
impl Prompts {
    pub fn unreliable(&mut self) {
        self.quiet_since = None;
        if self
            .current
            .as_ref()
            .is_some_and(|p| p.reason == Reason::Silence)
        {
            self.current = None;
        }
    }
    pub fn acknowledge(&mut self, now: Instant) {
        self.current = None;
        self.quiet_since = Some(now);
    }
    pub fn observe(
        &mut self,
        now: Instant,
        follow: Option<&Follow>,
        settings: &Settings,
        calls: &[ActiveCall],
        capture: &Capture,
    ) {
        if self.meeting != capture.active {
            *self = Self {
                meeting: capture.active.clone(),
                ..Self::default()
            };
        }
        let Some(follow) = follow.filter(|f| !f.calls.is_empty()) else {
            self.current = None;
            self.quiet_since = None;
            return;
        };
        if !settings.detection_enabled {
            *self = Self::default();
            return;
        }
        let live = calls.iter().any(|c| follow.follows(c));
        if !live {
            self.quiet_since = None;
            if settings.stop_when_call_ends && !follow.keep {
                self.current = None;
            } else if !self.end_announced {
                self.current = Some(Prompt {
                    meeting_id: follow.meeting.clone(),
                    call: follow.calls[0].clone(),
                    reason: Reason::Call,
                });
            }
            self.end_announced = true;
            return;
        }
        self.end_announced = false;
        if self
            .current
            .as_ref()
            .is_some_and(|p| p.reason == Reason::Call)
        {
            self.current = None;
        }
        if capture.paused {
            self.quiet_since = None;
            self.current = None;
            return;
        }
        let quiet = self.quiet_since.get_or_insert(now);
        if let Some(sound) = capture
            .output_sound_ago
            .and_then(|ago| now.checked_sub(ago))
        {
            *quiet = (*quiet).max(sound);
        }
        if now.saturating_duration_since(*quiet) >= SILENCE && self.current.is_none() {
            self.current = Some(Prompt {
                meeting_id: follow.meeting.clone(),
                call: follow.calls[0].clone(),
                reason: Reason::Silence,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auto_record::policy::Policy;
    fn call(pid: u32) -> ActiveCall {
        ActiveCall {
            app_name: "Teams".into(),
            process_name: "teams".into(),
            pid,
            is_browser: false,
            detected_at: chrono::Utc::now(),
        }
    }
    fn capture() -> Capture {
        Capture {
            active: Some("meeting".into()),
            ..Capture::default()
        }
    }
    #[test]
    fn all_followed_calls_must_end_before_the_backend_asks_once() {
        let now = Instant::now();
        let calls = [call(1), call(2)];
        let settings = Settings {
            stop_when_call_ends: false,
            ..Settings::default()
        };
        let mut policy = Policy::default();
        policy.observe(now, &settings, &calls, &capture());
        policy.observe(now, &settings, &calls[1..], &capture());
        assert!(policy.prompts.current.is_none());
        policy.observe(now, &settings, &[], &capture());
        assert_eq!(
            policy.prompts.current.as_ref().unwrap().reason,
            Reason::Call
        );
        policy.prompts.acknowledge(now);
        policy.observe(now + SILENCE, &settings, &[], &capture());
        assert!(policy.prompts.current.is_none());
    }
    #[test]
    fn unreliable_evidence_preserves_pending_and_acknowledged_call_end() {
        for acknowledged in [false, true] {
            let now = Instant::now();
            let calls = [call(1)];
            let settings = Settings {
                stop_when_call_ends: false,
                ..Settings::default()
            };
            let mut policy = Policy::default();
            policy.observe(now, &settings, &calls, &capture());
            policy.observe(now, &settings, &[], &capture());
            let pending = policy.prompts.current.clone();
            if acknowledged {
                policy.prompts.acknowledge(now);
            }
            policy.unreliable();
            if !acknowledged {
                assert_eq!(policy.prompts.current, pending);
            }
            policy.observe(now + Duration::from_secs(3), &settings, &[], &capture());
            if acknowledged {
                assert!(policy.prompts.current.is_none());
            } else {
                assert_eq!(policy.prompts.current, pending);
            }
        }
    }
    #[test]
    fn automatic_stop_owns_the_end_and_never_duplicates_a_prompt() {
        let now = Instant::now();
        let calls = [call(1)];
        let mut policy = Policy::default();
        let settings = Settings::default();
        policy.observe(now, &settings, &calls, &capture());
        policy.observe(now, &settings, &[], &capture());
        assert!(policy.stop_at.is_some());
        assert!(policy.prompts.current.is_none());
    }
    #[test]
    fn sound_and_acknowledgement_reset_silence_even_between_policy_polls() {
        let now = Instant::now();
        let calls = [call(1)];
        let mut policy = Policy::default();
        let settings = Settings::default();
        policy.observe(now, &settings, &calls, &capture());
        let sounded = Capture {
            output_sound_ago: Some(Duration::from_secs(1)),
            ..capture()
        };
        policy.observe(now + SILENCE, &settings, &calls, &sounded);
        assert!(policy.prompts.current.is_none());
        policy.observe(now + SILENCE * 2, &settings, &calls, &capture());
        assert_eq!(
            policy.prompts.current.as_ref().unwrap().reason,
            Reason::Silence
        );
        policy.prompts.acknowledge(now + SILENCE * 2);
        policy.observe(
            now + SILENCE * 3 - Duration::from_secs(1),
            &settings,
            &calls,
            &capture(),
        );
        assert!(policy.prompts.current.is_none());
        policy.observe(now + SILENCE * 3, &settings, &calls, &capture());
        assert!(policy.prompts.current.is_some());
        policy.unreliable();
        assert!(policy.prompts.current.is_none());
        policy.observe(now + SILENCE * 4, &settings, &calls, &capture());
        assert!(policy.prompts.current.is_none());
    }
    #[test]
    fn pause_and_unreliable_evidence_reset_the_clock_and_in_person_never_asks() {
        let now = Instant::now();
        let calls = [call(1)];
        let mut policy = Policy::default();
        let settings = Settings::default();
        policy.observe(now, &settings, &calls, &capture());
        let paused = Capture {
            paused: true,
            ..capture()
        };
        policy.observe(now + SILENCE, &settings, &calls, &paused);
        policy.observe(now + SILENCE * 2, &settings, &calls, &capture());
        assert!(policy.prompts.current.is_none());
        policy.unreliable();
        policy.observe(now + SILENCE * 3, &settings, &calls, &capture());
        assert!(policy.prompts.current.is_none());
        let mut in_person = Policy::default();
        in_person.observe(now, &settings, &[], &capture());
        in_person.observe(now + SILENCE * 10, &settings, &[], &capture());
        assert!(in_person.prompts.current.is_none());
    }
}
