// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use core_metrics::{Sampler, unix_ms_now};
use core_model::{MetricSample, SystemSnapshot};
use core_storage::TelemetryStore;
use tauri::{AppHandle, Emitter, Manager};

use crate::overlay::OverlayStore;

pub const SNAPSHOT_EVENT: &str = "metrics://snapshot";

pub const WATCHED_EVENT: &str = "metrics://watched";

pub struct Telemetry {
    stop: Arc<AtomicBool>,
    writer: Option<JoinHandle<()>>,
}

impl Telemetry {
    pub fn start(app: AppHandle, db_path: PathBuf) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel::<MetricSample>();

        let writer = {
            let stop = Arc::clone(&stop);
            std::thread::Builder::new()
                .name("telemetry-writer".into())
                .spawn(move || writer_loop(db_path, rx, stop))
                .ok()
        };

        let sampler_stop = Arc::clone(&stop);
        std::thread::Builder::new()
            .name("telemetry-sampler".into())
            .spawn(move || sampler_loop(app, tx, sampler_stop))
            .ok();

        Self { stop, writer }
    }

    pub fn stop(mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.writer.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for Telemetry {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn sampler_loop(app: AppHandle, tx: Sender<MetricSample>, stop: Arc<AtomicBool>) {
    let mut sampler = Sampler::new();
    let mut watched = true;
    while !stop.load(Ordering::Relaxed) {
        sampler.set_frame_counting(
            app.try_state::<OverlayStore>()
                .is_some_and(|overlay| overlay.shows("fps")),
        );
        let snapshot: SystemSnapshot = sampler.sample();
        let now = is_watched(&app);
        if now != watched {
            watched = now;
            let _ = app.emit(WATCHED_EVENT, watched);
            crate::ipc::window::set_memory_target(&app, watched);
        }
        let _ = tx.send(MetricSample::from_snapshot(&snapshot));
        if app.emit(SNAPSHOT_EVENT, &snapshot).is_err() {
            tracing::debug!("no window to receive snapshot");
        }
        let interval = app
            .try_state::<crate::settings::SettingsStore>()
            .map_or(1000, |settings| settings.get().metrics_interval_ms);
        std::thread::sleep(Duration::from_millis(u64::from(interval).max(250)));
    }
}

fn is_watched(app: &AppHandle) -> bool {
    app.get_webview_window("main").is_some_and(|window| {
        window.is_visible().unwrap_or(true) && !window.is_minimized().unwrap_or(false)
    })
}

fn writer_loop(db_path: PathBuf, rx: Receiver<MetricSample>, stop: Arc<AtomicBool>) {
    let mut store = match TelemetryStore::open(&db_path) {
        Ok(store) => store,
        Err(error) => {
            tracing::error!(%error, "could not open telemetry database; history disabled");
            return;
        }
    };
    const ADD_UP_EVERY: Duration = Duration::from_secs(60);
    let mut added_up = Instant::now();
    while !stop.load(Ordering::Relaxed) {
        match rx.recv_timeout(Duration::from_millis(500)) {
            Ok(sample) => {
                if let Err(error) = store.record(&sample) {
                    tracing::warn!(%error, "failed to record sample");
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
        if added_up.elapsed() >= ADD_UP_EVERY {
            flush(&mut store);
            added_up = Instant::now();
        }
    }
    while let Ok(sample) = rx.try_recv() {
        let _ = store.record(&sample);
    }
    flush(&mut store);
}

fn flush(store: &mut TelemetryStore) {
    if let Err(error) = store.rollup(unix_ms_now()) {
        tracing::warn!(%error, "rollup failed");
    }
    if let Err(error) = store.prune(unix_ms_now()) {
        tracing::warn!(%error, "prune failed");
    }
}
