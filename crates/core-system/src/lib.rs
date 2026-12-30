// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


pub mod autostart;
pub mod displays;
pub mod elevated_start;
pub mod elevation;
pub mod os;
pub mod power_plans;
pub mod restore_point;
pub mod startup;
pub mod tray_visibility;
pub mod user_process;
pub mod visual_effects;

pub use startup::{RemovedEntry, StartupManager};
