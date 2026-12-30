// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum Metric<T> {
    Available { value: T },
    Unavailable { reason: String },
}

pub fn not_sampled<T>() -> Metric<T> {
    Metric::unavailable("not sampled")
}

impl<T> Metric<T> {
    pub fn available(value: T) -> Self {
        Self::Available { value }
    }

    pub fn unavailable(reason: impl Into<String>) -> Self {
        Self::Unavailable {
            reason: reason.into(),
        }
    }

    pub fn value(&self) -> Option<&T> {
        match self {
            Self::Available { value } => Some(value),
            Self::Unavailable { .. } => None,
        }
    }

    pub fn is_available(&self) -> bool {
        matches!(self, Self::Available { .. })
    }

    pub fn map<U>(self, f: impl FnOnce(T) -> U) -> Metric<U> {
        match self {
            Self::Available { value } => Metric::Available { value: f(value) },
            Self::Unavailable { reason } => Metric::Unavailable { reason },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemSnapshot {
    pub captured_at_ms: i64,
    pub cpu: CpuSnapshot,
    pub gpu: GpuSnapshot,
    pub memory: MemorySnapshot,
    pub network: NetworkSnapshot,
    #[serde(default)]
    pub disk: DiskIoSnapshot,
    pub uptime_seconds: u64,
    #[serde(default = "not_sampled")]
    pub frame_rate: Metric<f32>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskIoSnapshot {
    pub read_bytes_per_sec: u64,
    pub write_bytes_per_sec: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CpuSnapshot {
    pub name: String,
    pub usage_percent: f32,
    pub cores: usize,
    pub temperature_c: Metric<f32>,
    pub package_watts: Metric<f32>,
    #[serde(default)]
    pub per_core: Vec<f32>,
    #[serde(default = "not_sampled")]
    pub clock_mhz: Metric<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GpuSnapshot {
    pub name: String,
    pub usage_percent: Metric<f32>,
    pub temperature_c: Metric<f32>,
    pub power_watts: Metric<f32>,
    pub memory_used_mb: Metric<u64>,
    pub memory_total_mb: Metric<u64>,
    #[serde(default = "not_sampled")]
    pub core_clock_mhz: Metric<u32>,
    #[serde(default = "not_sampled")]
    pub memory_clock_mhz: Metric<u32>,
    #[serde(default = "not_sampled")]
    pub fan_percent: Metric<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemorySnapshot {
    pub used_mb: u64,
    pub total_mb: u64,
    pub usage_percent: f32,
    pub swap_used_mb: u64,
    pub swap_total_mb: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkSnapshot {
    pub interface_name: String,
    pub rx_bytes_per_sec: u64,
    pub tx_bytes_per_sec: u64,
    pub total_rx_bytes: u64,
    pub total_tx_bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MetricSample {
    pub t_ms: i64,
    pub cpu_percent: f32,
    pub ram_percent: f32,
    pub gpu_percent: Option<f32>,
    pub rx_bytes_per_sec: u64,
    pub tx_bytes_per_sec: u64,
}

impl MetricSample {
    pub fn from_snapshot(snapshot: &SystemSnapshot) -> Self {
        Self {
            t_ms: snapshot.captured_at_ms,
            cpu_percent: snapshot.cpu.usage_percent,
            ram_percent: snapshot.memory.usage_percent,
            gpu_percent: snapshot.gpu.usage_percent.value().copied(),
            rx_bytes_per_sec: snapshot.network.rx_bytes_per_sec,
            tx_bytes_per_sec: snapshot.network.tx_bytes_per_sec,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DiskKind {
    Ssd,
    Hdd,
    Removable,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum DiskHealth {
    Good,
    Warning { reason: String },
    Critical { reason: String },
    Unknown { reason: String },
}

impl DiskHealth {
    pub fn from_wear(percent_remaining: u8) -> Self {
        match percent_remaining {
            0..=10 => Self::Critical {
                reason: format!("{percent_remaining}% life remaining"),
            },
            11..=25 => Self::Warning {
                reason: format!("{percent_remaining}% life remaining"),
            },
            _ => Self::Good,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskInfo {
    pub id: String,
    pub name: String,
    pub mount: String,
    pub kind: DiskKind,
    pub file_system: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
    pub used_bytes: u64,
    pub health: DiskHealth,
    #[serde(default)]
    pub smart: DiskSmart,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskSmart {
    pub temperature_c: Option<u8>,
    pub wear_percent: Option<u8>,
    pub power_on_hours: Option<u32>,
    pub read_errors: Option<u64>,
    pub write_errors: Option<u64>,
    pub predict_failure: Option<bool>,
    #[serde(default)]
    pub health_percent: Option<u8>,
    #[serde(default)]
    pub reallocated_sectors: Option<u64>,
    #[serde(default)]
    pub pending_sectors: Option<u64>,
    #[serde(default)]
    pub uncorrectable_errors: Option<u64>,
    #[serde(default)]
    pub data_read_bytes: Option<u64>,
    #[serde(default)]
    pub data_written_bytes: Option<u64>,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub unavailable_reason: Option<String>,
}

impl DiskSmart {
    pub fn is_empty(&self) -> bool {
        self.temperature_c.is_none()
            && self.wear_percent.is_none()
            && self.power_on_hours.is_none()
            && self.read_errors.is_none()
            && self.write_errors.is_none()
            && self.predict_failure.is_none()
            && self.health_percent.is_none()
            && self.reallocated_sectors.is_none()
            && self.pending_sectors.is_none()
            && self.uncorrectable_errors.is_none()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CleanTarget {
    UserTemp,
    WindowsTemp,
    Prefetch,
    RecycleBin,
    ThumbnailCache,
    ChromeCache,
    EdgeCache,
    BraveCache,
    OperaCache,
    FirefoxCache,
    ShaderCache,
    CrashDumps,
    WindowsUpdateCache,
    DeliveryOptimization,
    WindowsLogs,
    AppCaches,
    DevCaches,
}

impl CleanTarget {
    pub const ALL: [CleanTarget; 17] = [
        Self::UserTemp,
        Self::WindowsTemp,
        Self::Prefetch,
        Self::RecycleBin,
        Self::ThumbnailCache,
        Self::ChromeCache,
        Self::EdgeCache,
        Self::BraveCache,
        Self::OperaCache,
        Self::FirefoxCache,
        Self::ShaderCache,
        Self::CrashDumps,
        Self::WindowsUpdateCache,
        Self::DeliveryOptimization,
        Self::WindowsLogs,
        Self::AppCaches,
        Self::DevCaches,
    ];

    pub fn requires_admin(self) -> bool {
        matches!(
            self,
            Self::WindowsTemp
                | Self::Prefetch
                | Self::WindowsUpdateCache
                | Self::DeliveryOptimization
                | Self::WindowsLogs
        )
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::UserTemp => "User temporary files",
            Self::WindowsTemp => "Windows temporary files",
            Self::Prefetch => "Prefetch cache",
            Self::RecycleBin => "Recycle Bin",
            Self::ThumbnailCache => "Thumbnail and icon cache",
            Self::ChromeCache => "Google Chrome cache",
            Self::EdgeCache => "Microsoft Edge cache",
            Self::BraveCache => "Brave cache",
            Self::OperaCache => "Opera cache",
            Self::FirefoxCache => "Firefox cache",
            Self::ShaderCache => "GPU shader caches",
            Self::CrashDumps => "Crash dumps and error reports",
            Self::WindowsUpdateCache => "Windows Update downloads",
            Self::DeliveryOptimization => "Delivery Optimization cache",
            Self::WindowsLogs => "Windows setup and servicing logs",
            Self::AppCaches => "App caches (Discord, VS Code, Slack, Teams, Spotify)",
            Self::DevCaches => "Developer caches (npm, pip, NuGet, Yarn)",
        }
    }

    pub fn slug(self) -> &'static str {
        match self {
            Self::UserTemp => "user-temp",
            Self::WindowsTemp => "windows-temp",
            Self::Prefetch => "prefetch",
            Self::RecycleBin => "recycle-bin",
            Self::ThumbnailCache => "thumbnail-cache",
            Self::ChromeCache => "chrome-cache",
            Self::EdgeCache => "edge-cache",
            Self::BraveCache => "brave-cache",
            Self::OperaCache => "opera-cache",
            Self::FirefoxCache => "firefox-cache",
            Self::ShaderCache => "shader-cache",
            Self::CrashDumps => "crash-dumps",
            Self::WindowsUpdateCache => "windows-update-cache",
            Self::DeliveryOptimization => "delivery-optimization",
            Self::WindowsLogs => "windows-logs",
            Self::AppCaches => "app-caches",
            Self::DevCaches => "dev-caches",
        }
    }

    pub fn owner_processes(self) -> &'static [&'static str] {
        match self {
            Self::ChromeCache => &["chrome.exe"],
            Self::EdgeCache => &["msedge.exe"],
            Self::BraveCache => &["brave.exe"],
            Self::OperaCache => &["opera.exe"],
            Self::FirefoxCache => &["firefox.exe"],
            Self::AppCaches => &[
                "discord.exe",
                "code.exe",
                "slack.exe",
                "teams.exe",
                "spotify.exe",
            ],
            _ => &[],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SkipReason {
    TooRecent,
    ReparsePoint,
    OutsideAllowlist,
    Locked,
    Directory,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannedFile {
    pub path: String,
    pub size_bytes: u64,
    pub modified_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkippedFile {
    pub path: String,
    pub reason: SkipReason,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanPlan {
    pub plan_id: String,
    pub target: CleanTarget,
    pub files: Vec<PlannedFile>,
    pub skipped: Vec<SkippedFile>,
    pub total_bytes: u64,
    pub created_at_ms: i64,
    #[serde(default)]
    pub running_apps: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanReceipt {
    pub path: String,
    pub size_bytes: u64,
    pub status: CleanStatus,
    pub restore_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum CleanStatus {
    Quarantined,
    Emptied,
    Failed { error: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanReport {
    pub plan_id: String,
    pub target: CleanTarget,
    pub freed_bytes: u64,
    pub receipts: Vec<CleanReceipt>,
    pub finished_at_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuarantineEntry {
    pub id: String,
    pub original_path: String,
    pub size_bytes: u64,
    pub quarantined_at_ms: i64,
    pub expires_at_ms: i64,
    pub sha256: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Privilege {
    Standard,
    Elevated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AuditOutcome {
    Success,
    Failure,
    Cancelled,
    Denied,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditEntry {
    pub id: String,
    pub at_ms: i64,
    pub operation: String,
    pub phase: String,
    pub actor: String,
    pub privilege: Privilege,
    pub outcome: AuditOutcome,
    pub target_hash: String,
    pub risk: String,
    pub detail: String,
    pub session: String,
    pub version: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StartupLocation {
    CurrentUserRun,
    MachineRun,
    UserStartupFolder,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartupEntry {
    pub id: String,
    pub name: String,
    pub command: String,
    pub location: StartupLocation,
    pub enabled: bool,
    pub requires_admin: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HistoryRange {
    FiveMinutes,
    FifteenMinutes,
    OneHour,
    OneDay,
    OneMonth,
    OneYear,
}

impl HistoryRange {
    pub fn duration_ms(self) -> i64 {
        match self {
            Self::FiveMinutes => 5 * 60 * 1000,
            Self::FifteenMinutes => 15 * 60 * 1000,
            Self::OneHour => 60 * 60 * 1000,
            Self::OneDay => 24 * 60 * 60 * 1000,
            Self::OneMonth => 30 * 24 * 60 * 60 * 1000,
            Self::OneYear => 365 * 24 * 60 * 60 * 1000,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Recommendation {
    Safe,
    Review,
    Danger,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ChangeKind {
    Registry,
    Appx,
    ScheduledTask,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DebloatItem {
    pub id: String,
    pub category: String,
    pub name: String,
    pub description: String,
    pub recommendation: Recommendation,
    pub privilege: Privilege,
    pub kind: ChangeKind,
    pub target: String,
    pub windows11_only: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choice: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryChange {
    pub item_id: String,
    pub key: String,
    pub value_name: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DebloatPlan {
    pub plan_id: String,
    pub items: Vec<DebloatItem>,
    pub changes: Vec<RegistryChange>,
    pub created_at_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DebloatReceipt {
    pub item_id: String,
    pub applied: bool,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DebloatReport {
    pub plan_id: String,
    pub receipts: Vec<DebloatReceipt>,
    pub applied_count: usize,
    pub failed_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DebloatBackup {
    pub id: String,
    pub item_id: String,
    pub applied_at_ms: i64,
    pub key: String,
    pub value_name: String,
    pub original: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UpdateChannel {
    Stable,
    Beta,
    Off,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unavailable_metric_serialises_with_reason() {
        let metric: Metric<f32> = Metric::unavailable("no sensor");
        let json = serde_json::to_string(&metric).unwrap();
        assert!(json.contains("\"state\":\"unavailable\""));
        assert!(json.contains("no sensor"));
        assert!(!metric.is_available());
    }

    #[test]
    fn available_metric_round_trips() {
        let metric: Metric<u32> = Metric::available(7);
        let json = serde_json::to_string(&metric).unwrap();
        let decoded: Metric<u32> = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, Metric::available(7));
    }

    #[test]
    fn disk_health_thresholds() {
        assert_eq!(DiskHealth::from_wear(100), DiskHealth::Good);
        assert!(matches!(
            DiskHealth::from_wear(20),
            DiskHealth::Warning { .. }
        ));
        assert!(matches!(
            DiskHealth::from_wear(5),
            DiskHealth::Critical { .. }
        ));
    }

    #[test]
    fn map_preserves_unavailable_reason() {
        let metric: Metric<u32> = Metric::unavailable("requires admin");
        let mapped = metric.map(|v| v as f64);
        assert_eq!(mapped, Metric::unavailable("requires admin"));
    }

    #[test]
    fn sample_reduces_snapshot() {
        let snapshot = SystemSnapshot {
            captured_at_ms: 42,
            cpu: CpuSnapshot {
                name: "CPU".into(),
                usage_percent: 12.5,
                cores: 8,
                temperature_c: Metric::unavailable("no sensor"),
                package_watts: Metric::unavailable("no sensor"),
                per_core: vec![10.0, 15.0],
                clock_mhz: Metric::unavailable("no sensor"),
            },
            gpu: GpuSnapshot {
                name: "GPU".into(),
                usage_percent: Metric::available(30.0),
                temperature_c: Metric::unavailable("no sensor"),
                power_watts: Metric::unavailable("no sensor"),
                memory_used_mb: Metric::unavailable("no sensor"),
                memory_total_mb: Metric::unavailable("no sensor"),
                core_clock_mhz: Metric::unavailable("no sensor"),
                memory_clock_mhz: Metric::unavailable("no sensor"),
                fan_percent: Metric::unavailable("no sensor"),
            },
            memory: MemorySnapshot {
                used_mb: 4000,
                total_mb: 8000,
                usage_percent: 50.0,
                swap_used_mb: 0,
                swap_total_mb: 0,
            },
            network: NetworkSnapshot {
                interface_name: "Ethernet".into(),
                rx_bytes_per_sec: 100,
                tx_bytes_per_sec: 50,
                total_rx_bytes: 1000,
                total_tx_bytes: 500,
            },
            disk: DiskIoSnapshot::default(),
            uptime_seconds: 123,
            frame_rate: Metric::unavailable("no sensor"),
        };
        let sample = MetricSample::from_snapshot(&snapshot);
        assert_eq!(sample.cpu_percent, 12.5);
        assert_eq!(sample.gpu_percent, Some(30.0));
        assert_eq!(sample.rx_bytes_per_sec, 100);
    }
}
