//! Recordings that follow their call (spec 0118) and opt-in automatic
//! recording of detected calls (spec 0097, ADR 0023). Runs next to the
//! detector so it works with the window hidden in the tray.
use crate::library::Library;
use serde::Serialize;
use shared::ActiveCall;
use specta::Type;
use std::path::PathBuf;
use std::sync::{atomic::AtomicBool, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_notification::NotificationExt;

mod execute;
pub(crate) mod plan;
mod policy;
mod preferences;
mod prompts;
pub use policy::Settings;
use policy::{Capture, Policy};
pub use preferences::SettingsUpdate;

pub struct AutoRecord {
    settings: Mutex<Settings>,
    policy: Mutex<Policy>,
    /// The last capture stopped with its call, for the strip line.
    ended: Mutex<Option<EndedWithCall>>,
    path: PathBuf,
    migration: AtomicBool,
}

/// The live capture and the calls it follows.
#[derive(Clone, Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AutoRecordBinding {
    /// Set when automatic recording started the capture.
    session_id: Option<String>,
    meeting_id: String,
    calls: Vec<ActiveCall>,
    keep: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct EndedWithCall {
    meeting_id: String,
    app: String,
}
#[derive(Clone, Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AutoRecordStatus {
    settings: Settings,
    binding: Option<AutoRecordBinding>,
    /// Milliseconds until the pending automatic stop, if one is counting down.
    stop_in_ms: Option<u32>,
    ended: Option<EndedWithCall>,
    prompt: Option<prompts::Prompt>,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl AutoRecord {
    pub fn load(path: PathBuf) -> Self {
        let saved = std::fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok());
        let migration = saved
            .as_ref()
            .is_none_or(|v| v.get("detectionEnabled").is_none());
        let mut settings: Settings = saved
            .and_then(|v| serde_json::from_value(v).ok())
            .unwrap_or_default();
        settings.enabled &= settings.detection_enabled;
        Self {
            settings: Mutex::new(settings),
            policy: Mutex::default(),
            ended: Mutex::default(),
            path,
            migration: AtomicBool::new(migration),
        }
    }
    fn save(&self, settings: &Settings) -> Result<(), String> {
        let parent = self.path.parent().ok_or("auto-record path")?;
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        let mut file = tempfile::NamedTempFile::new_in(parent).map_err(|e| e.to_string())?;
        serde_json::to_writer(&mut file, settings).map_err(|e| e.to_string())?;
        file.as_file().sync_all().map_err(|e| e.to_string())?;
        file.persist(&self.path).map_err(|e| e.to_string())?;
        Ok(())
    }
    fn status(&self) -> AutoRecordStatus {
        let policy = lock(&self.policy);
        AutoRecordStatus {
            settings: lock(&self.settings).clone(),
            binding: policy.follow.as_ref().map(|f| AutoRecordBinding {
                session_id: f.session.clone(),
                meeting_id: f.meeting.clone(),
                calls: f.calls.clone(),
                keep: f.keep,
            }),
            stop_in_ms: policy.stop_at.map(|at| {
                at.saturating_duration_since(Instant::now())
                    .as_millis()
                    .min(u32::MAX as u128) as u32
            }),
            ended: lock(&self.ended).clone(),
            prompt: policy.prompts.current.clone(),
        }
    }
}

pub(crate) fn changed(app: &AppHandle) {
    let _ = tauri_specta::Event::emit(&crate::events::CaptureChanged::now(), app);
}
fn notify(app: &AppHandle, title: String, body: String) {
    if app
        .notification()
        .builder()
        .title(title)
        .body(body)
        .show()
        .is_err()
    {
        tracing::debug!("auto-record notification unavailable");
    }
}

#[tauri::command]
#[specta::specta]
pub fn auto_record_status(state: State<'_, AutoRecord>) -> AutoRecordStatus {
    state.status()
}
#[tauri::command]
#[specta::specta]
pub fn set_auto_record(
    app: AppHandle,
    state: State<'_, AutoRecord>,
    settings: SettingsUpdate,
) -> Result<AutoRecordStatus, String> {
    state.set_recording(settings, &app.state::<crate::call_detector::Detector>())?;
    changed(&app);
    Ok(state.status())
}
/// "Continuar gravando": the end of the followed calls no longer stops it.
#[tauri::command]
#[specta::specta]
pub async fn auto_record_keep(app: AppHandle) -> AutoRecordStatus {
    let state = app.state::<AutoRecord>();
    lock(&state.policy).keep();
    #[cfg(target_os = "linux")]
    if let Some(binding) = state.status().binding {
        if app
            .state::<Library>()
            .keep(binding.meeting_id)
            .await
            .is_err()
        {
            tracing::warn!("could not forward recording preference to recorder");
        }
    }
    changed(&app);
    state.status()
}

#[tauri::command]
#[specta::specta]
pub fn auto_record_acknowledge(app: AppHandle, state: State<'_, AutoRecord>) -> AutoRecordStatus {
    lock(&state.policy).prompts.acknowledge(Instant::now());
    changed(&app);
    state.status()
}

#[tauri::command]
#[specta::specta]
pub async fn auto_record_follow(
    app: AppHandle,
    state: State<'_, AutoRecord>,
    call: ActiveCall,
) -> Result<AutoRecordStatus, String> {
    let detected = app.state::<crate::call_detector::Detector>().active_calls();
    let call = detected
        .into_iter()
        .find(|c| policy::call_key(c) == policy::call_key(&call))
        .ok_or("call no longer detected")?;
    let snapshot = app.state::<Library>().status_value().await?;
    let capture = capture(&snapshot);
    let meeting = capture.active.ok_or("no live recording")?;
    {
        let mut policy = lock(&state.policy);
        if policy.follow.as_ref().is_some_and(|f| f.meeting != meeting) {
            policy.follow = None;
        }
        policy
            .follow
            .get_or_insert_with(|| policy::Follow::new(meeting, None, &[]))
            .adopt(std::slice::from_ref(&call));
        policy.prompts.acknowledge(Instant::now());
    }
    changed(&app);
    Ok(state.status())
}

/// A failed detector poll: evidence is unreliable, cancel any countdown.
pub fn unreliable(app: &AppHandle) {
    let Some(state) = app.try_state::<AutoRecord>() else {
        return;
    };
    let mut policy = lock(&state.policy);
    let moved = policy.stop_at.is_some()
        || policy
            .prompts
            .current
            .as_ref()
            .is_some_and(|p| p.reason == prompts::Reason::Silence);
    policy.unreliable();
    drop(policy);
    if moved {
        changed(app);
    }
}

/// Called after every successful detector poll with the active episodes.
pub async fn observe(app: &AppHandle, calls: &[ActiveCall]) {
    let Some(state) = app.try_state::<AutoRecord>() else {
        return;
    };
    let settings = lock(&state.settings).clone();
    let Ok(status) = app.state::<Library>().status_value().await else {
        return unreliable(app);
    };
    let capture = capture(&status);
    if capture.active.is_some() {
        lock(&state.ended).take();
    }
    let (command, moved, prompt) = {
        let mut policy = lock(&state.policy);
        let shape = |p: &Policy| {
            (
                p.stop_at,
                p.prompts.current.clone(),
                p.follow.as_ref().map(|f| (f.calls.len(), f.keep)),
            )
        };
        let before = shape(&policy);
        let command = policy.observe(Instant::now(), &settings, calls, &capture);
        // The first observation adopts an existing capture before any call can end.
        #[cfg(target_os = "linux")]
        if status["active"]["keepRecording"] == true
            && policy.follow.as_ref().is_some_and(|f| !f.keep)
        {
            policy.keep();
        }
        let prompt = (before.1 != policy.prompts.current)
            .then(|| policy.prompts.current.clone())
            .flatten();
        (command, before != shape(&policy), prompt)
    };
    if let Some(prompt) = prompt {
        if prompt.reason == prompts::Reason::Call {
            let title = rust_i18n::t!("callDetection.endedTitle").to_string();
            let body =
                rust_i18n::t!("callDetection.endedBody", app = prompt.call.app_name).to_string();
            if let Err(e) = crate::call_detector::notify_ended(app, title, body).await {
                tracing::warn!(error = %e, "call ended notification unavailable");
            }
        }
        crate::window::show_main(app);
        crate::window::request_attention(app);
    }
    if moved {
        changed(app);
    }
    if let Some(command) = command {
        let app = app.clone();
        tauri::async_runtime::spawn(async move { execute::execute(&app, command).await });
    }
}

fn capture(status: &serde_json::Value) -> Capture {
    Capture {
        active: status["active"]["meetingId"].as_str().map(str::to_owned),
        paused: status["active"]["paused"].as_bool().unwrap_or(false),
        output_sound_ago: status["active"]["output"]["soundAgoMs"]
            .as_u64()
            .map(Duration::from_millis),
        speech_ago: status["active"]["mic"]["speechAgoMs"]
            .as_u64()
            .map(Duration::from_millis),
    }
}
