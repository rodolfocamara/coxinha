//! "O que rolou na sua semana?" (spec 0138): the offered flag, and the
//! optional extraction through the owner's model (ADR 0027). Saving happens
//! in the frontend through the existing note, board and people commands.
use crate::settings_file;
use crate::titles::{self, watch::load_settings};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::path::Path;
use std::time::Duration;
use tauri::AppHandle;

pub mod model;
pub use model::{extract, ModelExtraction};

const FILE: &str = "week-context.json";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(120);

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Offer {
    offered: bool,
}

#[derive(Clone, Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct WeekContextStatus {
    /// The step already opened by itself once in this profile.
    pub offered: bool,
    /// The title model's target while it is on; the step offers it per run.
    pub model_target: Option<String>,
}

pub(crate) fn offered(path: &Path) -> bool {
    settings_file::load::<Offer>(path).offered
}

pub(crate) fn mark_offered(path: &Path) -> Result<(), String> {
    settings_file::save(path, &Offer { offered: true })
}

#[tauri::command]
#[specta::specta]
pub async fn week_context_status(app: AppHandle) -> Result<WeekContextStatus, String> {
    let settings = load_settings(&app);
    Ok(WeekContextStatus {
        offered: offered(&settings_file::app_file(&app, FILE)?),
        model_target: settings.enabled.then_some(settings.ssh_target),
    })
}

#[tauri::command]
#[specta::specta]
pub async fn week_context_mark_offered(app: AppHandle) -> Result<(), String> {
    mark_offered(&settings_file::app_file(&app, FILE)?)
}

/// Runs only when the title model is on; the frontend asks only after the
/// person checked the option in this run.
#[tauri::command]
#[specta::specta]
pub async fn week_context_model_extract(
    app: AppHandle,
    text: String,
    today: String,
) -> Result<ModelExtraction, String> {
    let settings = load_settings(&app);
    if !settings.enabled {
        return Err("the title model is off".into());
    }
    extract(&text, &today, |system, user| {
        let settings = settings.clone();
        async move {
            titles::chat(
                &settings,
                &system,
                &user,
                model::ANSWER_TOKENS,
                REQUEST_TIMEOUT,
            )
            .await
        }
    })
    .await
    .map_err(|error| {
        // Logged without content: the error never quotes the text.
        tracing::warn!(%error, "week context extraction failed");
        error
    })
}

#[cfg(test)]
mod tests;
