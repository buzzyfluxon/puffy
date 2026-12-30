// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


use std::sync::atomic::{AtomicU64, Ordering};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

use crate::settings::SettingsStore;

pub const JOB_PROGRESS_EVENT: &str = "job://progress";
pub const JOB_DONE_EVENT: &str = "job://done";

#[derive(Debug, Default)]
pub struct Jobs {
    next: AtomicU64,
}

impl Jobs {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn begin(
        &self,
        app: &AppHandle,
        kind: &'static str,
        title: impl Into<String>,
    ) -> JobHandle {
        let id = format!(
            "job-{}-{}",
            std::process::id(),
            core_cleaner::now_ms() + self.next.fetch_add(1, Ordering::Relaxed) as i64
        );
        let handle = JobHandle {
            app: app.clone(),
            id,
            kind,
            title: title.into(),
        };
        handle.progress(None, "Starting…");
        handle
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum JobUndo {
    QuarantineRestore { ids: Vec<String> },
    DebloatRevert { item_ids: Vec<String> },
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JobProgress {
    pub id: String,
    pub kind: &'static str,
    pub title: String,
    pub percent: Option<f32>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JobDone {
    pub id: String,
    pub kind: &'static str,
    pub title: String,
    pub ok: bool,
    pub summary: String,
    pub undo: Option<JobUndo>,
    pub finished_at_ms: i64,
}

#[derive(Debug)]
pub struct JobHandle {
    app: AppHandle,
    id: String,
    kind: &'static str,
    title: String,
}

impl JobHandle {
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn progress(&self, percent: Option<f32>, message: impl Into<String>) {
        let payload = JobProgress {
            id: self.id.clone(),
            kind: self.kind,
            title: self.title.clone(),
            percent: percent.map(|p| p.clamp(0.0, 100.0)),
            message: message.into(),
        };
        let _ = self.app.emit(JOB_PROGRESS_EVENT, payload);
    }

    pub fn finish(self, ok: bool, summary: impl Into<String>, undo: Option<JobUndo>) {
        let summary = summary.into();
        let payload = JobDone {
            id: self.id,
            kind: self.kind,
            title: self.title.clone(),
            ok,
            summary: summary.clone(),
            undo,
            finished_at_ms: core_cleaner::now_ms(),
        };
        let _ = self.app.emit(JOB_DONE_EVENT, payload);
        notify_if_backgrounded(&self.app, &self.title, &summary);
    }
}

fn notify_if_backgrounded(app: &AppHandle, title: &str, body: &str) {
    let allowed = app
        .try_state::<SettingsStore>()
        .is_some_and(|store| store.get().desktop_notifications);
    if !allowed {
        return;
    }
    let focused = app
        .get_webview_window("main")
        .and_then(|window| window.is_focused().ok())
        .unwrap_or(true);
    if focused {
        return;
    }
    if let Err(error) = app.notification().builder().title(title).body(body).show() {
        tracing::debug!(%error, "desktop notification failed");
    }
}

pub async fn blocking<T, F>(work: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, String> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|error| format!("background task failed: {error}"))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undo_serializes_with_camel_case_tag_and_fields() {
        let undo = JobUndo::DebloatRevert {
            item_ids: vec!["a".into()],
        };
        let json = serde_json::to_string(&undo).unwrap();
        assert_eq!(json, r#"{"kind":"debloatRevert","itemIds":["a"]}"#);
        let restore = JobUndo::QuarantineRestore { ids: vec![] };
        assert_eq!(
            serde_json::to_string(&restore).unwrap(),
            r#"{"kind":"quarantineRestore","ids":[]}"#
        );
    }
}
