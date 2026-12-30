// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


pub mod backup;
pub mod catalog;
pub mod components;
pub mod fixes;
pub mod gear;
pub mod inventory;
pub mod makers;
pub mod online;
pub mod problems;
pub mod programs;
pub mod scan;
pub mod store;
pub mod wua;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DriverCategory {
    Processor,
    Display,
    Audio,
    Network,
    Bluetooth,
    Storage,
    System,
    Usb,
    Input,
    Printer,
    Camera,
    Other,
}

impl DriverCategory {
    pub fn from_class(class: &str) -> Self {
        match class.to_ascii_lowercase().as_str() {
            "processor" => Self::Processor,
            "display" => Self::Display,
            "media" | "audioendpoint" | "audio" => Self::Audio,
            "net" | "netservice" | "nettrans" | "netclient" => Self::Network,
            "bluetooth" | "bthenum" | "bthledevice" => Self::Bluetooth,
            "diskdrive" | "hdc" | "scsiadapter" | "volume" | "storagevolume" | "cdrom" | "nvme" => {
                Self::Storage
            }
            "system" | "computer" | "firmware" | "softwarecomponent" | "securitydevices"
            | "extension" | "battery" => Self::System,
            "usb" | "usbdevice" => Self::Usb,
            "hidclass" | "keyboard" | "mouse" => Self::Input,
            "printer" | "printqueue" => Self::Printer,
            "camera" | "image" => Self::Camera,
            _ => Self::Other,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceDriver {
    pub device_id: String,
    pub name: String,
    pub category: DriverCategory,
    pub class: String,
    pub manufacturer: String,
    pub provider: String,
    pub version: String,
    pub date: Option<String>,
    pub inf: String,
    pub signed: bool,
    pub signer: String,
    pub hardware_ids: Vec<String>,
    pub problem_code: u32,
    pub problem: Option<String>,
    #[serde(default)]
    pub is_virtual: bool,
}

impl DeviceDriver {
    pub fn is_third_party(&self) -> bool {
        let inf = self.inf.to_ascii_lowercase();
        inf.starts_with("oem") && inf.ends_with(".inf")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OfferSource {
    #[default]
    WindowsUpdate,
    Catalog,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DriverOffer {
    pub update_id: String,
    pub title: String,
    pub provider: String,
    pub manufacturer: String,
    pub model: String,
    pub hardware_id: String,
    pub class: String,
    pub version: Option<String>,
    pub date: Option<String>,
    pub size_bytes: Option<u64>,
    pub description: String,
    #[serde(default)]
    pub source: OfferSource,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DriverStatus {
    Outdated,
    Missing,
    Problem,
    UpToDate,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanItem {
    pub device: DeviceDriver,
    pub status: DriverStatus,
    pub offer: Option<DriverOffer>,
    pub ignored: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanReport {
    pub scanned_at_ms: u64,
    pub items: Vec<ScanItem>,
    pub unmatched_offers: Vec<DriverOffer>,
    pub online: bool,
    pub offer_error: Option<String>,
    #[serde(default)]
    pub maker_updates: Vec<makers::MakerUpdate>,
    #[serde(default)]
    pub sources: Vec<makers::SourceState>,
}

pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

#[derive(Debug, Clone)]
pub struct CommandOutput {
    pub success: bool,
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

pub fn run_hidden(program: &str, args: &[&str]) -> std::io::Result<CommandOutput> {
    let mut command = std::process::Command::new(program);
    command.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let output = command.output()?;
    Ok(CommandOutput {
        success: output.status.success(),
        code: output.status.code(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    })
}

#[cfg(test)]
pub(crate) fn test_device(id: &str, hardware: &str, problem: u32) -> DeviceDriver {
    DeviceDriver {
        device_id: id.into(),
        name: id.into(),
        category: DriverCategory::Display,
        class: "Display".into(),
        manufacturer: String::new(),
        provider: String::new(),
        version: "1.0".into(),
        date: None,
        inf: "oem1.inf".into(),
        signed: true,
        signer: String::new(),
        hardware_ids: vec![hardware.into()],
        problem_code: problem,
        problem: None,
        is_virtual: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classes_map_to_categories() {
        assert_eq!(
            DriverCategory::from_class("Display"),
            DriverCategory::Display
        );
        assert_eq!(DriverCategory::from_class("MEDIA"), DriverCategory::Audio);
        assert_eq!(DriverCategory::from_class("Net"), DriverCategory::Network);
        assert_eq!(
            DriverCategory::from_class("whatever"),
            DriverCategory::Other
        );
    }
}
