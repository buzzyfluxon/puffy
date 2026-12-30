use windows::Networking::Connectivity::NetworkInformation;
use windows::Networking::NetworkOperators::{NetworkOperatorTetheringManager as Manager, TetheringOperationStatus, TetheringOperationalState as State};

pub const PAGE: &str = "ms-settings:network-mobilehotspot";

fn manager() -> Option<Manager> {
    Manager::CreateFromConnectionProfile(&NetworkInformation::GetInternetConnectionProfile().ok()?).ok()
}
pub fn get() -> Option<bool> {
    match manager()?.TetheringOperationalState().ok()? {
        State::Off => Some(false),
        State::On | State::InTransition => Some(true),
        _ => None,
    }
}
pub fn switch(on: bool) -> bool {
    let done = || {
        let m = manager()?;
        let a = if on { m.StartTetheringAsync() } else { m.StopTetheringAsync() };
        a.ok()?.join().ok()?.Status().ok()
    };
    done() == Some(TetheringOperationStatus::Success)
}
