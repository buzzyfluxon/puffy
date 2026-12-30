use crate::image::{self, Pixels};
use crate::tray::Icon;
use crate::util::{reg_bytes, reg_keys, reg_text};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::w;
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, HWND_MESSAGE};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Maker {
    Nvidia,
    Amd,
}
impl Maker {
    pub fn name(self) -> &'static str {
        match self {
            Maker::Nvidia => "NVIDIA",
            Maker::Amd => "AMD Software",
        }
    }
    fn programs(self) -> &'static [&'static str] {
        match self {
            Maker::Nvidia => &["NVIDIA App", "NVIDIA GeForce Experience", "GeForce Experience", "NVIDIA Control Panel"],
            Maker::Amd => &["AMD Software", "AMD Radeon Software", "AMD Radeon Settings"],
        }
    }
    fn owners(self) -> &'static [&'static str] {
        match self {
            Maker::Nvidia => &["nvdisplay.container.exe", "nvcontainer.exe"],
            Maker::Amd => &["radeonsoftware.exe"],
        }
    }
    pub fn opens<'a>(self, apps: impl Iterator<Item = (&'a str, &'a str)> + Clone) -> Vec<(&'a str, &'a str)> {
        self.programs().iter().flat_map(|p| apps.clone().filter(move |a| a.1.starts_with(p))).collect()
    }
}

const SELDOM: Duration = Duration::from_secs(60);
const PATIENCE: Duration = Duration::from_secs(6);

pub struct Makers {
    since: Instant,
    amd: Option<(Instant, bool)>,
    pictures: [Option<Option<Arc<Pixels>>>; 2],
}
impl Default for Makers {
    fn default() -> Self {
        Makers { since: Instant::now(), amd: None, pictures: [None, None] }
    }
}
impl Makers {
    pub fn missing(&mut self, there: &[Icon]) -> Vec<Icon> {
        if self.since.elapsed() < PATIENCE {
            return vec![];
        }
        let mut out = vec![];
        let nvidia = nvidia_window();
        if nvidia != 0 && !there.iter().any(|i| i.hwnd == nvidia && i.available()) {
            out.extend(self.icon(Maker::Nvidia));
        }
        if self.amd(there) {
            out.extend(self.icon(Maker::Amd));
        }
        out
    }
    fn amd(&mut self, there: &[Icon]) -> bool {
        if there.iter().any(|i| i.pin_key.starts_with("app:radeonsoftware:") && i.available()) {
            return false;
        }
        if self.amd.is_none_or(|a| a.0.elapsed() > SELDOM) {
            let runs = reg_keys(HKEY_CURRENT_USER, r"Software\AMD").iter().any(|k| k == "CN")
                && !reg_text(HKEY_CURRENT_USER, r"Software\AMD\CN", "SystemTray").is_some_and(|v| v.eq_ignore_ascii_case("false"))
                && crate::procs::writes().iter().any(|p| Maker::Amd.owners().contains(&p.1.to_lowercase().as_str()));
            self.amd = Some((Instant::now(), runs));
        }
        self.amd.is_some_and(|a| a.1)
    }
    fn icon(&mut self, m: Maker) -> Option<Icon> {
        let image = self.pictures[m as usize].get_or_insert_with(|| picture(m).map(Arc::new)).clone()?;
        Some(Icon::of_maker(m, image))
    }
}

fn nvidia_window() -> isize {
    unsafe { FindWindowExW(Some(HWND_MESSAGE), None, w!("NotificationIconWindowClass"), w!("NotificationIconWindow")) }.map_or(0, crate::util::id)
}

const REMEMBERED: &str = r"Control Panel\NotifyIconSettings";
fn picture(m: Maker) -> Option<Pixels> {
    let owned = |k: &String| {
        let file = reg_text(HKEY_CURRENT_USER, &format!(r"{REMEMBERED}\{k}"), "ExecutablePath").unwrap_or_default().to_lowercase();
        file.rsplit('\\').next().is_some_and(|f| m.owners().contains(&f))
    };
    let snapshot = |k: &String| reg_bytes(HKEY_CURRENT_USER, &format!(r"{REMEMBERED}\{k}"), "IconSnapshot");
    let remembered = reg_keys(HKEY_CURRENT_USER, REMEMBERED).iter().filter(|k| owned(k)).filter_map(snapshot).find_map(|b| image::decode(&b, 64).ok());
    remembered.or_else(|| {
        let apps = crate::apps::installed();
        let found = m.opens(apps.iter().map(|a| (a.id.as_str(), a.name.as_str())));
        found.first().and_then(|a| crate::apps::icon(a.0, 32, false))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_opens_what_is_installed() {
        let apps = [("cp", "NVIDIA Control Panel"), ("x", "Notes"), ("app", "NVIDIA App"), ("amd", "AMD Software: Adrenalin Edition")];
        let opens = |m: Maker| m.opens(apps.iter().copied()).into_iter().map(|a| a.0).collect::<Vec<_>>();
        assert_eq!(opens(Maker::Nvidia), ["app", "cp"]);
        assert_eq!(opens(Maker::Amd), ["amd"]);
        assert!(Maker::Nvidia.opens([("x", "Notes")].into_iter()).is_empty());
    }
    #[test]
    fn the_real_ones_get_time_to_come() {
        assert!(Makers::default().missing(&[]).is_empty());
    }
    #[test]
    #[ignore = "depends on the graphics card of this computer"]
    fn what_this_computer_has() {
        let mut m = Makers { since: Instant::now() - PATIENCE, ..Default::default() };
        let t = Instant::now();
        let first = m.missing(&[]);
        let took = t.elapsed();
        let t = Instant::now();
        let again = m.missing(&[]);
        println!("{:?} in {took:?}, then {:?}", first.iter().map(|i| (&i.pin_key, i.image.as_ref().map(|p| (p.w, p.h)))).collect::<Vec<_>>(), t.elapsed());
        assert_eq!(first, again);
    }
}
