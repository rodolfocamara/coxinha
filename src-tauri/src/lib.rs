//! Coxinha library entry point.
//!
//! - Sets up logging
//! - Registers Tauri plugins
//! - Creates the tray icon
//! - Registers global shortcuts
//! - Exposes typed IPC commands (specta)

// Port from Handy (ADR-0014). Items stay `pub` so spec 0007 wires
// the recorder into them directly — the whole module is dead code
// in the crate today and `#[allow(dead_code)]` here keeps the port
// faithful without sprinkling the allow attribute on every symbol.
mod app_paths;
#[allow(dead_code)]
mod audio_toolkit;
mod auto_record;
mod board;
mod board_agents;
mod calendar;
mod call_detector;
mod cli;
mod config;
mod db;
mod desktop;
mod diarizer;
mod events;
mod items;
mod library;
#[cfg(target_os = "linux")]
mod native_audio;
mod note_errors;
mod obsidian;
mod recorder;
mod recorder_transfer;
mod shortcuts;
mod signals;
mod storage;
mod summaries;
mod summarizer;
// Spec 0097 P4: the meeting actor wires this in; nothing calls it yet.
mod settings_file;
mod speech_download;
mod speech_models;
mod titles;
mod transcriber;
mod tray;
mod week_context;
mod window;

use std::sync::Arc;
use tauri::Manager;
use tokio::sync::Mutex;
use tracing::info;

use crate::config::AppState;

// Load YAML locale files from `src-tauri/locales/` at compile time.
// Use `t!("tray.open")` etc. from anywhere in the crate.
rust_i18n::i18n!("locales", fallback = "en");

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(target_os = "linux")]
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--record-v1")) {
        let ok = std::env::args_os()
            .nth(2)
            .is_some_and(|root| library::recorder::run(std::path::Path::new(&root)).is_ok());
        std::process::exit(if ok { 0 } else { 1 });
    }
    if cli::requested() {
        std::process::exit(cli::main());
    }
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "coxinha=debug,info".into()),
        )
        .init();

    set_initial_locale();

    info!("Coxinha starting...");

    let test_profile = app_paths::TestProfile::from_env().expect("valid native test profile");
    let mut context = tauri::generate_context!();
    if let Some(profile) = &test_profile {
        for window in &mut context.config_mut().app.windows {
            window.data_directory = Some(profile.webview());
            // WKWebView does not support a custom data directory. Its ephemeral
            // store prevents persistent browser data on macOS as well.
            window.incognito = true;
        }
    }

    let specta_builder = build_specta();

    #[cfg(all(debug_assertions, dev))]
    export_bindings_if_changed(&specta_builder);

    let mut builder = tauri::Builder::default();
    // Registered first so a second launch only reveals the running one (ADR 0025).
    // Native test profiles run side by side, so they skip it.
    if test_profile.is_none() {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _| {
            #[cfg(target_os = "linux")]
            if _args.len() == 2 && _args[1] == "--prepare-update-v1" {
                desktop::request_update(app);
                return;
            }
            window::show_main(app);
        }));
    }
    builder
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(shortcuts::handle_shortcut)
                .build(),
        )
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--hidden"]),
        ))
        .invoke_handler(specta_builder.invoke_handler())
        .setup(move |app| {
            specta_builder.mount_events(app);
            let logs = match &test_profile {
                Some(profile) => profile.logs(),
                None => app.path().app_log_dir()?,
            };
            let library = match &test_profile {
                Some(profile) => profile.library(),
                None => app.path().app_data_dir()?.join("meeting-library"),
            };
            app.manage(desktop::Desktop::new(logs)?);
            let handle = app.handle().clone();
            let notify: library::Notifier = Box::new(move || {
                let _ = tauri_specta::Event::emit(&events::CaptureChanged::now(), &handle);
            });
            app.manage(library::Library::open(library, Some(notify))?);
            // Spec 0097 P3: the actor learns the persisted live settings once at start.
            {
                let settings = library::load_live_settings(app.handle());
                let live = app.state::<library::Library>().inner().clone();
                let retention = library::load_audio_retention(app.handle()).policy();
                tauri::async_runtime::spawn(async move {
                    let _ = live.configure_live(settings).await;
                    let _ = live.configure_retention(retention).await;
                });
            }
            #[cfg(target_os = "linux")]
            app.manage(Arc::new(native_audio::NativeAudio::start(
                native_audio::app_origins(app.config()),
            )?));

            // Tauri's .setup is sync; block_on is the bridge for
            // AppState::initialize's async signature.
            let state =
                tauri::async_runtime::block_on(async { AppState::initialize(app.handle()).await })?;

            shortcuts::register_all(app.handle(), &state.config.shortcuts)?;

            if !state.config.locale.is_empty() {
                rust_i18n::set_locale(&normalize_locale(&state.config.locale));
            }

            // Hot-path commands take `tauri::State<'_, Arc<Storage>>`
            // directly so saves don't serialize against searches via
            // the AppState mutex. Commands spanning multiple
            // subsystems still go through the full state below.
            app.state::<library::Library>()
                .reconcile_session_notes(state.storage.clone());
            app.manage(state.storage.clone());

            let shared_state = Arc::new(Mutex::new(state));
            app.manage(shared_state);

            tray::setup(app.handle())?;
            window::fit_main_to_work_area(app.handle());
            if !std::env::args().any(|arg| arg == "--hidden") {
                window::show_main(app.handle());
            }

            let auto_record = auto_record::AutoRecord::load(match &test_profile {
                Some(profile) => profile.root.join("app-data/auto-record.json"),
                None => app.path().app_data_dir()?.join("auto-record.json"),
            });
            let detector = call_detector::Detector::default();
            detector.set_enabled(auto_record.detection_enabled());
            app.manage(auto_record);
            app.manage(detector);
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                if let Err(e) = call_detector::run_loop(handle).await {
                    tracing::error!("Call detector loop failed: {:?}", e);
                }
            });

            recorder_transfer::start(app.handle().clone(), test_profile.as_ref())?;
            calendar::spawn_refresh(app.handle().clone());
            summaries::spawn(app.handle().clone());
            info!("Coxinha ready");
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" {
                    api.prevent_close();
                    desktop::close_requested(window.app_handle());
                }
            }
        })
        .build(context)
        .expect("error while building tauri application")
        .run(|_, _| {});
}

/// Escape hatch for integration tests in `tests/perf_*.rs` that
/// need Storage/Db without booting a Tauri `AppHandle`. Not part of
/// the public API.
#[doc(hidden)]
pub mod perf_helpers {
    use std::path::{Path, PathBuf};
    use std::sync::Arc;

    use crate::db::Db;
    use crate::storage::Storage;

    /// Mirrors what `AppState::initialize` does for the vault
    /// layout — stays a single source of truth so tests don't drift
    /// when the expected subdirs change.
    pub fn fresh_vault(root: &Path) {
        crate::config::bootstrap_vault(root).expect("bootstrap_vault");
    }

    pub fn open_db(path: &Path) -> Db {
        Db::open(path).expect("open DB")
    }

    pub fn storage(vault: PathBuf, db: Arc<Db>) -> Arc<Storage> {
        Arc::new(Storage::new(vault, db))
    }
}

/// Wired with every IPC command and event so `run()` and any future
/// stand-alone exporter share one command list.
pub fn build_specta() -> tauri_specta::Builder<tauri::Wry> {
    tauri_specta::Builder::<tauri::Wry>::new()
        .commands(tauri_specta::collect_commands![
            recorder_transfer::recorder_delivery,
            calendar::calendar_status,
            calendar::calendar_begin,
            calendar::photos::directory_photos_disable,
            calendar::calendar_complete,
            calendar::calendar_cancel,
            calendar::calendar_sync,
            calendar::calendar_disconnect,
            calendar::categories::calendar_set_categories,
            calendar::create::calendar_create_event,
            calendar::details::calendar_open_link,
            calendar::respond::calendar_respond,
            board::board_load,
            board::board_save,
            board::board_export_recovery,
            board_agents::board_agents_load,
            board_agents::board_agents_clear,
            board_agents::board_agents_open,
            board_agents::board_revisions,
            items::items_list,
            items::items_include,
            items::items_reference,
            items::items_remove_reference,
            items::items_remove_file,
            items::items_open,
            items::items_reveal,
            items::links_list,
            items::links_add,
            items::links_remove,
            desktop::desktop_diagnostic,
            desktop::desktop_diagnostic_info,
            desktop::desktop_flush_result,
            desktop::desktop_flush_started,
            desktop::desktop_recovery_response,
            library::library_import_audio,
            library::library_recognition,
            library::library_enrollment_candidates,
            library::library_enroll_selected_turns,
            library::library_voice_profiles,
            library::library_voice_profiles_page,
            library::library_person_samples_page,
            library::library_person_samples,
            library::library_revoke_voice_sample,
            library::library_voice_comparison,
            library::library_reject_speaker,
            library::library_retry_voice,
            library::library_forget_voice,
            library::library_remember_voice,
            library::library_voice_memory,
            library::library_speaker_levels,
            library::library_participant_context,
            library::library_set_participant_context,
            library::library_sessions,
            library::library_delete_local_sessions,
            library::library_session,
            library::library_create_session,
            library::library_update_session,
            library::library_ensure_personal_note,
            library::library_start_session,
            library::library_list,
            library::library_sources,
            library::library_start,
            library::library_status,
            library::library_pause,
            library::library_stop,
            library::library_detail,
            library::library_recover,
            library::library_process,
            library::library_processing,
            library::library_create_person,
            library::library_import_people,
            library::person_photo_index,
            library::person_photo,
            library::directory_photos_status,
            library::library_confirm_speaker,
            library::library_revoke_assignment,
            library::library_edit_segment,
            commands::create_note,
            commands::update_note,
            commands::delete_note,
            commands::restore_note,
            commands::list_notes,
            commands::get_note,
            commands::search_notes,
            commands::list_meetings,
            commands::get_meeting,
            commands::start_recording,
            commands::stop_recording,
            commands::transcribe_meeting,
            commands::summarize_meeting,
            call_detector::set_call_detection_enabled,
            call_detector::call_detection_status,
            auto_record::auto_record_status,
            auto_record::set_auto_record,
            auto_record::auto_record_keep,
            auto_record::auto_record_acknowledge,
            auto_record::auto_record_follow,
            library::live_settings,
            library::set_live_settings,
            library::audio_retention_settings,
            library::set_audio_retention_settings,
            library::library_keep_audio,
            library::library_calendar_matches,
            library::universal_search,
            library::library_resolve_calendar_match,
            speech_download::speech_model_download,
            speech_download::speech_default_processing_config,
            library::library_live_transcript,
            library::library_live_status,
            library::library_live_pause,
            library::library_live_resume,
            titles::watch::title_llm_settings,
            titles::watch::set_title_llm_settings,
            titles::watch::title_llm_test,
            titles::watch::library_title_suggestion,
            titles::watch::library_dismiss_title_suggestion,
            summaries::library_meeting_summary,
            summaries::library_summarize,
            week_context::week_context_status,
            week_context::week_context_mark_offered,
            week_context::week_context_model_extract,
            signals::library_meeting_signals,
            signals::library_set_meeting_mark,
            commands::save_attachment,
            commands::get_config,
            commands::update_config,
            shortcuts::shortcut_status,
            shortcuts::set_shortcut,
            commands::list_obsidian_vaults,
            commands::get_or_create_daily_note,
            commands::get_backlinks,
            commands::rebuild_from_vault,
            commands::list_tags,
            commands::list_notes_by_tag,
        ])
        .events(tauri_specta::collect_events![
            events::Navigate,
            events::CallDetected,
            events::CaptureChanged,
            events::SessionsChanged,
            events::RecordingProgress,
            events::TranscriptionProgress,
        ])
}

pub fn typescript_bindings(builder: &tauri_specta::Builder<tauri::Wry>) -> Result<String, String> {
    use specta_typescript::{BigIntExportBehavior, Typescript};
    let language = Typescript::default()
        .bigint(BigIntExportBehavior::Number)
        .header("// @ts-nocheck\n/* eslint-disable */\n");
    builder
        .export_str(language)
        .map(|source| {
            source
                .lines()
                .map(str::trim_end)
                .collect::<Vec<_>>()
                .join("\n")
                + "\n"
        })
        .map_err(|e| e.to_string())
}

/// Write `src/lib/bindings.ts` from the specta Builder, but **only
/// if the generated content differs from what's on disk**. A naive
/// unconditional write fires Vite's HMR on every `cargo run` even
/// when nothing changed — and during dev that can race with
/// in-flight IPC calls by reloading types mid-flight.
#[cfg(all(debug_assertions, dev))]
fn export_bindings_if_changed(builder: &tauri_specta::Builder<tauri::Wry>) {
    use std::fs;
    use std::path::Path;

    let new_content = match typescript_bindings(builder) {
        Ok(s) => s,
        Err(e) => {
            tracing::warn!("specta export failed: {e}");
            return;
        }
    };

    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/lib/bindings.ts");
    if let Ok(existing) = fs::read_to_string(&path) {
        if existing == new_content {
            return;
        }
    }
    if let Err(e) = fs::write(&path, new_content) {
        tracing::warn!("failed to write {}: {e}", path.display());
    }
}

/// Seed `rust-i18n` with the OS locale before the tray menu or any
/// other `t!(...)` call runs. The persisted config may override this
/// later during `AppState::initialize`.
fn set_initial_locale() {
    if let Some(locale) = sys_locale::get_locale() {
        rust_i18n::set_locale(&normalize_locale(&locale));
    }
}

/// Maps an OS or settings tag (`pt_BR.UTF-8`, `pt-BR`, `pt`, `en-US`) to a catalog
/// locale: the exact tag, else the base language, else a regional catalog of that
/// language, else English.
fn normalize_locale(raw: &str) -> String {
    let tag = raw.split('.').next().unwrap_or_default().replace('_', "-");
    let base = tag.split('-').next().unwrap_or_default().to_lowercase();
    let available = rust_i18n::available_locales!();
    let find =
        |want: &dyn Fn(&str) -> bool| available.iter().find(|l| want(l)).map(|l| l.to_string());
    find(&|l| l.eq_ignore_ascii_case(&tag))
        .or_else(|| find(&|l| l.eq_ignore_ascii_case(&base)))
        .or_else(|| find(&|l| l.to_lowercase().starts_with(&format!("{base}-"))))
        .unwrap_or_else(|| "en".into())
}

#[cfg(test)]
mod locale_tests {
    use super::normalize_locale;
    use rust_i18n::t;

    #[test]
    fn os_and_settings_tags_reach_the_portuguese_catalog() {
        for raw in ["pt_BR.UTF-8", "pt-BR", "pt", "PT_br"] {
            assert_eq!(normalize_locale(raw), "pt-BR", "{raw}");
        }
        assert_eq!(normalize_locale("en_US.UTF-8"), "en");
        assert_eq!(normalize_locale("de-DE"), "en");
    }

    #[test]
    fn tray_and_exit_strings_resolve_in_both_catalogs() {
        assert_eq!(t!("tray.quit", locale = "en"), "Quit");
        assert_eq!(t!("tray.quit", locale = "pt-BR"), "Sair");
        assert_eq!(
            t!("desktop.hiddenTitle", locale = "en"),
            "Coxinha is still running"
        );
        assert_eq!(t!("desktop.exit", locale = "pt-BR"), "Salvar e sair");
        // The every-locale-per-key files keep working next to them.
        assert_eq!(
            t!("callDetection.title", locale = "pt-BR"),
            "Possível reunião detectada"
        );
    }
}

mod commands {
    use super::*;
    use crate::storage::Storage;
    use shared::*;
    use uuid::Uuid;

    #[tauri::command]
    #[specta::specta]
    pub async fn create_note(
        storage: tauri::State<'_, Arc<Storage>>,
        title: String,
        content: String,
    ) -> Result<Note, String> {
        storage
            .create_note(&title, &content)
            .await
            .map_err(crate::note_errors::ipc_error)
    }

    #[tauri::command]
    #[specta::specta]
    pub async fn update_note(
        storage: tauri::State<'_, Arc<Storage>>,
        id: Uuid,
        content: String,
    ) -> Result<Note, String> {
        storage
            .update_note(id, &content)
            .await
            .map_err(crate::note_errors::ipc_error)
    }

    #[tauri::command]
    #[specta::specta]
    pub async fn delete_note(
        storage: tauri::State<'_, Arc<Storage>>,
        library: tauri::State<'_, library::Library>,
        id: Uuid,
    ) -> Result<(), String> {
        library.delete_note(storage.inner().clone(), id).await
    }

    /// Spec 0112 P3: a deleted note goes to `.coxinha/trash/`; this brings it back.
    #[tauri::command]
    #[specta::specta]
    pub async fn restore_note(
        storage: tauri::State<'_, Arc<Storage>>,
        id: Uuid,
    ) -> Result<Note, String> {
        storage
            .restore_note(id)
            .await
            .map_err(crate::note_errors::ipc_error)
    }

    #[tauri::command]
    #[specta::specta]
    pub async fn list_notes(storage: tauri::State<'_, Arc<Storage>>) -> Result<Vec<Note>, String> {
        storage.list_notes().await.map_err(|e| e.to_string())
    }

    #[tauri::command]
    #[specta::specta]
    pub async fn get_note(
        storage: tauri::State<'_, Arc<Storage>>,
        id: Uuid,
    ) -> Result<NoteContent, String> {
        storage
            .get_note(id)
            .await
            .map_err(crate::note_errors::ipc_error)
    }

    #[tauri::command]
    #[specta::specta]
    pub async fn search_notes(
        storage: tauri::State<'_, Arc<Storage>>,
        query: String,
    ) -> Result<Vec<Note>, String> {
        storage
            .search_notes(&query)
            .await
            .map_err(|e| e.to_string())
    }

    #[tauri::command]
    #[specta::specta]
    pub async fn list_meetings(
        storage: tauri::State<'_, Arc<Storage>>,
    ) -> Result<Vec<Meeting>, String> {
        storage.list_meetings().await.map_err(|e| e.to_string())
    }

    #[tauri::command]
    #[specta::specta]
    pub async fn get_meeting(
        storage: tauri::State<'_, Arc<Storage>>,
        id: Uuid,
    ) -> Result<Meeting, String> {
        storage.get_meeting(id).await.map_err(|e| e.to_string())
    }

    #[tauri::command]
    #[specta::specta]
    pub async fn start_recording(
        state: tauri::State<'_, Arc<Mutex<AppState>>>,
        title: String,
    ) -> Result<Uuid, String> {
        let mut state = state.lock().await;
        state
            .recorder
            .start(&title)
            .await
            .map_err(|e| e.to_string())
    }

    #[tauri::command]
    #[specta::specta]
    pub async fn stop_recording(
        state: tauri::State<'_, Arc<Mutex<AppState>>>,
    ) -> Result<Meeting, String> {
        let mut state = state.lock().await;
        state.recorder.stop().await.map_err(|e| e.to_string())
    }

    /// TODO(spec 0008): orchestrate recorder → transcriber → diarizer
    /// → write `transcript.json` → flip `has_transcript`. Left as a
    /// deliberate bail! so the IPC surface exists without pretending
    /// to work.
    #[tauri::command]
    #[specta::specta]
    pub async fn transcribe_meeting(
        _state: tauri::State<'_, Arc<Mutex<AppState>>>,
        _id: Uuid,
    ) -> Result<Transcript, String> {
        Err("transcribe_meeting is not wired yet (see spec 0008)".into())
    }

    #[tauri::command]
    #[specta::specta]
    pub async fn summarize_meeting(
        state: tauri::State<'_, Arc<Mutex<AppState>>>,
        id: Uuid,
    ) -> Result<String, String> {
        let state = state.lock().await;
        state
            .summarizer
            .summarize_meeting(id)
            .await
            .map_err(|e| e.to_string())
    }

    #[tauri::command]
    #[specta::specta]
    pub async fn save_attachment(
        storage: tauri::State<'_, Arc<Storage>>,
        filename: String,
        bytes: Vec<u8>,
    ) -> Result<String, String> {
        storage
            .save_attachment(&filename, &bytes)
            .await
            .map_err(|e| e.to_string())
    }

    #[tauri::command]
    #[specta::specta]
    pub async fn get_config(
        state: tauri::State<'_, Arc<Mutex<AppState>>>,
    ) -> Result<AppConfig, String> {
        let state = state.lock().await;
        Ok(state.config.clone())
    }

    #[tauri::command]
    #[specta::specta]
    pub async fn update_config(
        state: tauri::State<'_, Arc<Mutex<AppState>>>,
        mut config: AppConfig,
    ) -> Result<(), String> {
        let mut state = state.lock().await;
        // A page's copy of the config is older than a rebind: `set_shortcut` owns these.
        config.shortcuts = state.config.shortcuts.clone();
        state.update_config(config).await.map_err(|e| e.to_string())
    }

    /// Settings (spec 0037) calls this to populate the "Adopt an
    /// Obsidian vault" picker. Returns `[]` when Obsidian isn't
    /// installed — never an error in that case.
    #[tauri::command]
    #[specta::specta]
    pub async fn list_obsidian_vaults() -> Result<Vec<ObsidianVault>, String> {
        crate::obsidian::detect_vaults().map_err(|e| e.to_string())
    }

    /// Returns today's daily note (or `date`'s, `YYYY-MM-DD`),
    /// creating the file from the default template on first use.
    /// Idempotent — the same day always resolves to the same `Note`.
    #[tauri::command]
    #[specta::specta]
    pub async fn get_or_create_daily_note(
        storage: tauri::State<'_, Arc<Storage>>,
        date: Option<String>,
    ) -> Result<Note, String> {
        storage
            .get_or_create_daily_note(date.as_deref())
            .await
            .map_err(crate::note_errors::ipc_error)
    }

    /// Notes that `[[…]]`-link to this one. Match is resolved
    /// against the target's current title and filename stem, so
    /// renames don't orphan backlinks (spec 0013).
    #[tauri::command]
    #[specta::specta]
    pub async fn get_backlinks(
        storage: tauri::State<'_, Arc<Storage>>,
        id: Uuid,
    ) -> Result<Vec<Note>, String> {
        storage.backlinks(id).await.map_err(|e| e.to_string())
    }

    /// Wipe the notes index and rebuild it by walking the current
    /// vault. Filesystem stays authoritative — the command makes
    /// the invariant operational for the "adopt an Obsidian vault"
    /// flow (spec 0037) and for disaster recovery when `index.db`
    /// is lost (spec 0005 acceptance).
    #[tauri::command]
    #[specta::specta]
    pub async fn rebuild_from_vault(
        storage: tauri::State<'_, Arc<Storage>>,
    ) -> Result<RebuildStats, String> {
        storage
            .rebuild_from_vault()
            .await
            .map_err(crate::note_errors::ipc_error)
    }

    #[tauri::command]
    #[specta::specta]
    pub async fn list_tags(
        storage: tauri::State<'_, Arc<Storage>>,
    ) -> Result<Vec<TagCount>, String> {
        storage.list_tags().await.map_err(|e| e.to_string())
    }

    #[tauri::command]
    #[specta::specta]
    pub async fn list_notes_by_tag(
        storage: tauri::State<'_, Arc<Storage>>,
        tag: String,
    ) -> Result<Vec<Note>, String> {
        storage
            .list_notes_by_tag(&tag)
            .await
            .map_err(|e| e.to_string())
    }
}
