//! Library operations for automatic recording (spec 0097). The same actions
//! and storage permit as the IPC commands; no capture path of its own.
use super::sessions::SessionAction;
use super::*;
use crate::storage::Storage;
use coxinha_core::store::session::NewSession;
use std::sync::Arc;

async fn mutate(
    library: &Library,
    storage: &Arc<Storage>,
    action: Action,
) -> Result<Value, String> {
    let _permit = storage.mutation_permit().await.map_err(|e| e.to_string())?;
    library.ask(action).await
}

impl Library {
    pub(crate) async fn status_value(&self) -> Result<Value, String> {
        self.ask(Action::Status).await
    }
    pub(crate) async fn stop_capture(&self) -> Result<Value, String> {
        self.ask(Action::Stop).await
    }
    pub(crate) async fn session_list(&self) -> Result<Value, String> {
        self.ask(Action::Session(SessionAction::List)).await
    }
    pub(crate) async fn create_session(
        &self,
        storage: &Arc<Storage>,
        input: NewSession,
    ) -> Result<Value, String> {
        mutate(self, storage, Action::Session(SessionAction::Create(input))).await
    }
    pub(crate) async fn update_session(
        &self,
        storage: &Arc<Storage>,
        session: &str,
        input: NewSession,
    ) -> Result<Value, String> {
        mutate(
            self,
            storage,
            Action::Session(SessionAction::Update(session.to_owned(), input)),
        )
        .await
    }
    /// False when the session no longer holds `expected` (spec 0148).
    pub(crate) async fn replace_session_if(
        &self,
        storage: &Arc<Storage>,
        session: &str,
        expected: NewSession,
        input: NewSession,
    ) -> Result<bool, String> {
        let action = SessionAction::ReplaceIf(session.to_owned(), expected, input);
        let done = mutate(self, storage, Action::Session(action)).await?;
        Ok(done == Value::Bool(true))
    }
    /// Same as `library_start_session`: the title comes from the session.
    pub(crate) async fn start_session(
        &self,
        storage: &Arc<Storage>,
        session: &str,
        title: String,
        mic: String,
        output: String,
    ) -> Result<Value, String> {
        mutate(
            self,
            storage,
            Action::Start {
                session: Some(session.to_owned()),
                title,
                mic,
                output,
            },
        )
        .await
    }
    /// Single conditional update in the actor: a manual rename always wins.
    pub(crate) async fn retitle_if(
        &self,
        storage: &Arc<Storage>,
        session: &str,
        expected: &str,
        title: &str,
    ) -> Result<bool, String> {
        let value = mutate(
            self,
            storage,
            Action::Session(SessionAction::RetitleIf(
                session.to_owned(),
                expected.to_owned(),
                title.to_owned(),
            )),
        )
        .await?;
        Ok(value.as_bool().unwrap_or(false))
    }
    pub(crate) async fn set_participants(
        &self,
        meeting: &str,
        people: Value,
    ) -> Result<Value, String> {
        self.ask(Action::SetParticipantContext(meeting.to_owned(), people))
            .await
    }
}
