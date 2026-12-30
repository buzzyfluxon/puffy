use crate::util::{data_dir, now, take};
use std::collections::HashMap;
use std::path::PathBuf;
use windows::core::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Task {
    pub name: String,
    pub words: String,
    pub open: String,
    pub icon: Option<char>,
    pub area: String,
}

const FOLDERS: [&str; 2] = ["shell:::{ED7BA470-8E54-465E-825C-99712043E01C}", "shell:::{21EC2020-3AEA-1069-A2DD-08002B30309D}"];

const PAGES: &str = "\
A9 recall|AIComponents aicomponents|About about|AccountsEmailApp emailandaccounts|AccountsPicture yourinfo|AccountsSync backup|\
AccountsUsers otherusers|Activate activation|AdvancedApps advanced-apps|AdvancedSystemSettings developers|AppActions appactions|\
AppBrowserProtection windowsdefender|AppUpdates appupdate|AppsDefaults defaultapps|AppsForWebsites appsforwebsites|\
AppsNotifications notifications|Audio sound|Background personalization-background|C2D clicktodo|Clipboard clipboard|\
Colors colors|Continuum project|DeviceEncryption deviceencryption|Devices connecteddevices|DevicesCameras camera|\
DevicesDL personalization-lighting|DevicesKeyboard devices-keyboard|DevicesMobileDevices mobile-devices|DevicesPen pen|\
DevicesPrinters printers|DevicesTouch devices-touch|DevicesTouchpad devices-touchpad|EaseOfAccessAudio easeofaccess-audio|\
EaseOfAccessClosedCaptioning easeofaccess-closedcaptioning|EaseOfAccessColorFilter easeofaccess-colorfilter|\
EaseOfAccessEyeGaze easeofaccess-eyecontrol|EaseOfAccessHearingAids easeofaccess-hearingaids|\
EaseOfAccessHighContrast easeofaccess-highcontrast|EaseOfAccessKeyboard easeofaccess-keyboard|\
EaseOfAccessMagnifier easeofaccess-magnifier|EaseOfAccessMouse easeofaccess-mouse|\
EaseOfAccessMousePointer easeofaccess-mousepointer|EaseOfAccessNarrator easeofaccess-narrator|\
EaseOfAccessReadingAssist easeofaccess-readingassist|EaseOfAccessScreenTint easeofaccess-screentint|\
EaseOfAccessSpeechRecognition easeofaccess-speechrecognition|EaseOfAccessTextCursor easeofaccess-cursor|\
EaseOfAccessTextSize easeofaccess-display|EaseOfAccessVisualEffects easeofaccess-visualeffects|FindMyDevice findmydevice|\
Flights windowsinsider|Focus quiethours|Fonts fonts|GameBar gaming-gamebar|GameDVR gaming-gamedvr|GameMode gaming-gamemode|\
GamingPosture gaming-fullscreen|InstalledApps appsfeatures|LockScreen lockscreen|Maps maps|MultiTasking multitasking|\
NetworkAirplaneMode network-airplanemode|NetworkDialup network-dialup|NetworkDirectAccess network-directaccess|\
NetworkEthernet network-ethernet|NetworkManageAdapterOptions network-advancedsettings|NetworkMobileBroadband network-cellular|\
NetworkMobileHotspot network-mobilehotspot|NetworkProxy network-proxy|NetworkVPN network-vpn|NetworkWiFi network-wifi|\
OptionalFeatures optionalfeatures|OtherUsers otherusers|PCSystemAutoPlay autoplay|PCSystemBluetooth bluetooth|\
PCSystemDeviceSettings mousetouchpad|PCSystemDevices connecteddevices|PCSystemDisplay display|PCSystemDisplayRemote project|\
PasskeysManagement savedpasskeys|Personalization60813048 personalization-contextmenu|PersonalizationTextInput personalization-textinput|\
PersonalizeCopilot personalization-copilot|PowerAndBattery powersleep|PrivacyAccountInfo privacy-accountinfo|\
PrivacyActivityHistory privacy-activityhistory|PrivacyAppDiagnostics privacy-appdiagnostics|\
PrivacyAppRequestedDownloads privacy-automaticfiledownloads|PrivacyBackgroundApps privacy-backgroundapps|\
PrivacyBroadFileSystemAccess privacy-broadfilesystemaccess|PrivacyCalendar privacy-calendar|PrivacyCallHistory privacy-callhistory|\
PrivacyContacts privacy-contacts|PrivacyCustomPeripherals privacy-customdevices|PrivacyDocuments privacy-documents|\
PrivacyDownloadsFolder privacy-downloadsfolder|PrivacyEmail privacy-email|PrivacyForegroundTextAccess privacy-foregroundtextaccess|\
PrivacyGaze privacy-eyetracker|PrivacyGeneral privacy-general|\
PrivacyGraphicsCaptureProgrammatic privacy-graphicscaptureprogrammatic|\
PrivacyGraphicsCaptureWithoutBorder privacy-graphicscapturewithoutborder|PrivacyHumanPresence privacy-presencesensing|\
PrivacyLocation privacy-location|PrivacyMessaging privacy-messaging|PrivacyMicrophone privacy-microphone|\
PrivacyMotionData privacy-motion|PrivacyMusicLibrary privacy-musiclibrary|PrivacyNotifications privacy-notifications|\
PrivacyPasskeys privacy-passkeys|PrivacyPersonalization privacy-speechtyping|PrivacyPhoneCall privacy-phonecalls|\
PrivacyPictures privacy-pictures|PrivacyRadios privacy-radios|PrivacySIUFSettings privacy-feedback|PrivacySpeech privacy-speech|\
PrivacySystemAIModels privacy-systemaimodels|PrivacyTasks privacy-tasks|PrivacyVideos privacy-videos|\
PrivacyVoiceActivation privacy-voiceactivation|PrivacyWebcam privacy-webcam|RadialController wheel|\
RationalizedSearchSettings search|RemoteDesktop remotedesktop|RestoreMusUpdate windowsupdate|RestoreOneBackup backup|\
RestoreRestore recovery|Resume system-resume|SearchIndex cortana-windowssearch|SearchPermissionsAndHistory search-permissions|\
SecurityDeviceProtection windowsdefender|SecurityVirusThreat windowsdefender|SharedExperiences crossdevice|\
SignInOptions signinoptions|Speech speech|Start personalization-start|Startup startupapps|\
StorageSenseStorageOverview storagesense|SystemComponents systemcomponents|Taskbar taskbar|Themes themes|\
TimeRegionDateTime dateandtime|TimeRegionKeyboard typing|TimeRegionLanguage regionlanguage|TimeRegionSpelling typing|\
Troubleshoot troubleshoot|Usb usb|UserIntent deviceusage|Video videoplayback|WindowsDefender windowsdefender|\
WorkAccess workplace|YourFamilyGroup family-group";

fn of_use(page: &str) -> bool {
    let has = unsafe { GetSystemMetrics(SM_DIGITIZER) } as u32;
    match page {
        "DevicesTouch" => has & 3 != 0,
        "DevicesPen" => has & 12 != 0,
        "A9" | "AIComponents" | "C2D" | "CloudPC" | "EaseOfAccessEyeGaze" | "NetworkDirectAccess" | "PrivacyGaze" | "PrivacyHumanPresence" | "PrivacySystemAIModels" | "PersonalizeCopilot" => false,
        _ => true,
    }
}

fn between<'a>(s: &'a str, from: &str, to: &str) -> Option<&'a str> {
    let s = &s[s.find(from)? + from.len()..];
    Some(&s[..s.find(to)?])
}
struct Entry<'a> {
    page: &'a str,
    name: &'a str,
    words: &'a str,
    icon: Option<char>,
}
fn entries(xml: &str) -> Vec<Entry<'_>> {
    xml.split("<SearchableContent")
        .skip(1)
        .filter_map(|e| {
            let page = between(e, "<PageID>SettingsPage", "<").or_else(|| between(e, "Type=\"Page\">SettingsPage", "<"))?;
            let own = between(e, "<FontFamily>", "<").is_some_and(|f| f == "Segoe Fluent Icons" || f == "Segoe MDL2 Assets");
            let icon = between(e, "<Glyph>", "<").filter(|_| own).and_then(|g| g.chars().next());
            Some(Entry { page, name: between(e, "<Description>", "<")?, words: between(e, "<HighKeywords>", "<").unwrap_or_default(), icon })
        })
        .collect()
}
fn address(page: &str, known: &HashMap<&str, &str>) -> Option<String> {
    let page = ["Old", "NS", "2"].iter().find_map(|end| page.strip_suffix(end).filter(|p| known.contains_key(p))).unwrap_or(page);
    known.get(page).filter(|_| of_use(page)).map(|a| if *a == "windowsdefender" { "windowsdefender:".into() } else { format!("ms-settings:{a}") })
}
fn resolve(text: &str) -> String {
    if !text.starts_with('@') {
        return text.into();
    }
    let mut b = [0u16; 2048];
    unsafe { SHLoadIndirectString(&HSTRING::from(text), &mut b, None) }.map(|_| crate::util::text(&b)).unwrap_or_default()
}

fn list() -> Option<(PathBuf, i64)> {
    let dir = PathBuf::from(std::env::var_os("SystemRoot")?).join(r"ImmersiveControlPanel\Settings");
    let at = |p: &PathBuf| p.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs() as i64);
    std::fs::read_dir(dir).ok()?.flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "xml")).filter_map(|p| at(&p).map(|t| (p, t))).max_by_key(|p| p.1)
}
fn settings() -> Vec<Task> {
    let known: HashMap<&str, &str> = PAGES.split('|').filter_map(|p| p.split_once(' ')).collect();
    let Some(xml) = list().and_then(|(p, _)| std::fs::read_to_string(p).ok()) else { return vec![] };
    let mut out: Vec<Task> = vec![];
    let mut seen: HashMap<(String, String), usize> = HashMap::new();
    for e in entries(&xml) {
        let Some(open) = address(e.page, &known) else { continue };
        let (name, words) = (resolve(e.name), resolve(e.words));
        if name.is_empty() {
            continue;
        }
        match seen.get(&(name.to_lowercase(), open.clone())) {
            Some(&i) => out[i].words = format!("{};{words}", out[i].words),
            None => {
                seen.insert((name.to_lowercase(), open.clone()), out.len());
                out.push(Task { name, words, open, icon: e.icon, area: String::new() });
            }
        }
    }
    out
}

fn each(folder: &str, mut f: impl FnMut(IShellItem) -> bool) -> Result<()> {
    unsafe {
        let folder: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(folder), None)?;
        let list: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
        loop {
            let mut one = [None];
            let mut n = 0;
            if list.Next(&mut one, Some(&mut n)).is_err() || n == 0 {
                return Ok(());
            }
            if one[0].take().is_none_or(&mut f) {
                return Ok(());
            }
        }
    }
}
fn called(i: &IShellItem, how: SIGDN) -> String {
    unsafe { i.GetDisplayName(how) }.map(take).unwrap_or_default()
}
fn control_panel() -> Vec<Task> {
    let area = unsafe { SHCreateItemFromParsingName::<_, _, IShellItem>(h!("::{26EE0668-A00A-44D7-9371-BEB064C98683}"), None) }.map(|i| called(&i, SIGDN_NORMALDISPLAY)).unwrap_or_default();
    let mut out: Vec<Task> = vec![];
    for f in FOLDERS {
        let _ = each(f, |i| {
            let words = i.cast::<IShellItem2>().and_then(|i| unsafe { i.GetString(&windows::Win32::Storage::EnhancedStorage::PKEY_Keywords) }).map(take).unwrap_or_default();
            let t = Task { name: called(&i, SIGDN_NORMALDISPLAY), words, open: called(&i, SIGDN_DESKTOPABSOLUTEPARSING), icon: None, area: area.clone() };
            if fine(&t.open) && !t.name.is_empty() && !out.iter().any(|o| o.name == t.name) {
                out.push(t);
            }
            false
        });
    }
    out
}

fn fine(open: &str) -> bool {
    open.starts_with("ms-settings:") || open == "windowsdefender:" || open.starts_with("::{")
}
fn write(tasks: &[Task]) -> String {
    let clean = |s: &str| s.replace(['\t', '\n', '\r'], " ");
    tasks.iter().map(|t| format!("{}\t{}\t{}\t{}\t{}\n", clean(&t.name), clean(&t.words), clean(&t.open), t.icon.map(String::from).unwrap_or_default(), clean(&t.area))).collect()
}
fn read(text: &str) -> Vec<Task> {
    text.lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            let [name, words, open, icon, area] = f[..] else { return None };
            fine(open).then(|| Task { name: name.into(), words: words.into(), open: open.into(), icon: icon.chars().next(), area: area.into() })
        })
        .collect()
}
pub fn all() -> Vec<Task> {
    let file = data_dir().join("settings-list.txt");
    let key = format!("1 {} {} {}", list().map_or(0, |l| l.1), unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() }, now() / 604_800);
    if let Some((k, rest)) = std::fs::read_to_string(&file).ok().as_deref().and_then(|t| t.split_once('\n')) {
        let v = read(rest);
        if k == key && !v.is_empty() {
            return v;
        }
    }
    unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
    }
    let mut v = settings();
    v.extend(control_panel());
    let _ = std::fs::write(&file, format!("{key}\n{}", write(&v)));
    v
}

fn item(place: &str) -> Option<IShellItem> {
    let direct = unsafe { SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(place), None) }.ok();
    direct.or_else(|| {
        let mut found = None;
        for f in FOLDERS {
            let _ = each(f, |i| {
                if called(&i, SIGDN_DESKTOPABSOLUTEPARSING) == place {
                    found = Some(i);
                }
                found.is_some()
            });
            if found.is_some() {
                break;
            }
        }
        found
    })
}
pub fn open(place: &str) -> bool {
    let go = || -> Result<()> {
        unsafe {
            let list = SHGetIDListFromObject(&item(place).ok_or(Error::empty())?)?;
            let mut e = SHELLEXECUTEINFOW { cbSize: size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_INVOKEIDLIST | SEE_MASK_FLAG_NO_UI, lpIDList: list as _, nShow: SW_SHOWNORMAL.0, ..Default::default() };
            let r = ShellExecuteExW(&mut e);
            windows::Win32::System::Com::CoTaskMemFree(Some(list as _));
            r
        }
    };
    go().is_ok()
}

pub fn program(typed: &str) -> Option<String> {
    let t = typed.trim();
    if t.len() < 2 || !t.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c)) || t.starts_with('.') {
        return None;
    }
    let windows = PathBuf::from(std::env::var_os("SystemRoot")?);
    let names: Vec<String> = if t.contains('.') { vec![t.into()] } else { [".exe", ".msc", ".cpl"].iter().map(|e| format!("{t}{e}")).collect() };
    let runs = |n: &str| [".exe", ".msc", ".cpl"].iter().any(|e| n.to_ascii_lowercase().ends_with(e));
    names.iter().filter(|n| runs(n)).find_map(|n| [windows.join("System32"), windows.clone()].iter().map(|d| d.join(n)).find(|p| p.is_file())).map(|p| p.to_string_lossy().into_owned())
}
pub fn place(typed: &str) -> Option<(String, bool)> {
    let t = typed.trim().trim_matches('"');
    if !t.starts_with('%') && t.get(1..3) != Some(":\\") {
        return None;
    }
    let mut b = [0u16; 1024];
    let n = unsafe { windows::Win32::System::Environment::ExpandEnvironmentStringsW(&HSTRING::from(t), Some(&mut b)) };
    let full = crate::util::text(&b);
    let disk = full.get(..3).filter(|d| n > 0 && d.ends_with(":\\"))?;
    if unsafe { windows::Win32::Storage::FileSystem::GetDriveTypeW(&HSTRING::from(disk)) } == 4 {
        return None;
    }
    let m = std::fs::metadata(&full).ok()?;
    Some((full, m.is_dir()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_kinds_of_list_are_read() {
        let known: HashMap<&str, &str> = PAGES.split('|').filter_map(|p| p.split_once(' ')).collect();
        assert!(known.len() > 130 && known.iter().all(|(p, a)| !p.is_empty() && a.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')));
        let new = "<PCSettings><SearchableContent><ApplicationInformation><FontFamily>Segoe Fluent Icons</FontFamily><Glyph>\u{E702}</Glyph></ApplicationInformation><PageID>SettingsPageBackground2</PageID><Description>Picture</Description><HighKeywords>wallpaper;desktop</HighKeywords></SearchableContent>";
        let old = "<SearchableContent IncludeWithFeature=\"X\"><FontFamily>Settings Fluent Icons</FontFamily><Glyph>\u{E702}</Glyph><Node Type=\"Page\">SettingsPageAbout</Node><Description>About</Description></SearchableContent><SearchableContent><PageID>{6E6D}</PageID><Description>x</Description></SearchableContent>";
        let all = format!("{new}{old}");
        let v = entries(&all);
        assert_eq!(v.iter().map(|e| (e.name, e.words, e.icon.is_some())).collect::<Vec<_>>(), [("Picture", "wallpaper;desktop", true), ("About", "", false)]);
        assert_eq!(address(v[0].page, &known).as_deref(), Some("ms-settings:personalization-background"));
        assert_eq!(address("NeverHeardOf", &known), None);
    }
    #[test]
    fn the_file_is_not_trusted() {
        let t = |open: &str| Task { name: "A\tb".into(), words: "x;y".into(), open: open.into(), icon: Some('c'), area: "Z".into() };
        let v = read(&write(&[t("ms-settings:about"), t("::{26EE0668}\\0"), t("C:\\evil.exe"), t("cmd /c x")]));
        assert_eq!(v.iter().map(|t| (t.name.as_str(), t.open.as_str())).collect::<Vec<_>>(), [("A b", "ms-settings:about"), ("A b", "::{26EE0668}\\0")]);
    }
    #[test]
    fn programs_and_places_can_be_typed() {
        let ends = |t: &str, e: &str| program(t).is_some_and(|p| p.to_lowercase().ends_with(e));
        assert!(ends("cmd", r"system32\cmd.exe") && ends("devmgmt.msc", r"system32\devmgmt.msc") && ends("appwiz", "appwiz.cpl") && ends("regedit", "regedit.exe"));
        assert!(["kernel32.dll", r"..\cmd", "a", "no-such-thing", "cmd /c"].iter().all(|t| program(t).is_none()));
        assert!(place("%SystemRoot%").is_some_and(|p| p.1) && place(r"C:\no such thing").is_none() && place("windows").is_none());
    }
    #[test]
    #[ignore = "reads the lists of this computer"]
    fn those_of_this_computer() {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        let t = std::time::Instant::now();
        let s = settings();
        println!("{} settings after {:?}", s.len(), t.elapsed());
        let c = control_panel();
        println!("{} of the control panel after {:?}", c.len(), t.elapsed());
        let t = std::time::Instant::now();
        let text = write(&[s.clone(), c.clone()].concat());
        println!("{} bytes, read again: {} in {:?}", text.len(), read(&text).len(), t.elapsed());
        for t in s.iter().chain(&c).filter(|t| t.name.to_lowercase().contains("environ")) {
            println!("{t:?}");
        }
        let t = std::time::Instant::now();
        println!("{} of {} can be opened, {:?} for all", c.iter().filter(|t| item(&t.open).is_some()).count(), c.len(), t.elapsed());
        if let Some(t) = std::env::var("SMOOTH_OPEN").ok().and_then(|n| c.iter().find(|t| t.name.contains(&n))) {
            println!("opened {}: {}", t.name, open(&t.open));
            std::thread::sleep(std::time::Duration::from_secs(4));
        }
        let apps = crate::apps::installed();
        for n in ["Event Viewer", "Services", "Registry Editor", "Computer Management", "Disk Cleanup", "Command Prompt", "Windows Tools", "Control Panel"] {
            println!("{n}: {}", apps.iter().any(|a| a.name == n));
        }
    }
}
