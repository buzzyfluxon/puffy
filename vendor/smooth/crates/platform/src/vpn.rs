use windows::core::{Interface, Result};
use windows::Networking::Vpn::*;

pub const PAGE: &str = "ms-settings:network-vpn";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Vpn {
    pub name: String,
    pub connected: bool,
}

fn profiles() -> Result<(VpnManagementAgent, Vec<IVpnProfile>)> {
    let a = VpnManagementAgent::new()?;
    let all = a.GetProfilesAsync()?.join()?.into_iter().collect();
    Ok((a, all))
}
pub fn list() -> Vec<Vpn> {
    let one = |p: &IVpnProfile| {
        let state = p.cast::<VpnNativeProfile>().and_then(|p| p.ConnectionStatus()).or_else(|_| p.cast::<VpnPlugInProfile>()?.ConnectionStatus());
        Some(Vpn { name: p.ProfileName().ok()?.to_string(), connected: state == Ok(VpnManagementConnectionStatus::Connected) })
    };
    profiles().map_or(vec![], |(_, all)| all.iter().filter_map(one).collect())
}
pub fn switch(name: &str, on: bool) -> bool {
    let done = || {
        let (a, all) = profiles().ok()?;
        let p = all.into_iter().find(|p| p.ProfileName().is_ok_and(|n| n == name))?;
        let a = if on { a.ConnectProfileAsync(&p) } else { a.DisconnectProfileAsync(&p) };
        a.ok()?.join().ok()
    };
    done() == Some(VpnManagementErrorStatus::Ok)
}
