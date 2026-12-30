use crate::startup::system;
use crate::util;
use windows::Win32::Foundation::*;
use windows::Win32::System::Services::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Running,
    Stopped,
    Changing,
    Paused,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Service {
    pub name: String,
    pub title: String,
    pub status: Status,
    pub pid: u32,
}

pub fn list() -> Vec<Service> {
    let mut out = vec![];
    unsafe {
        let Ok(m) = OpenSCManagerW(None, None, SC_MANAGER_ENUMERATE_SERVICE) else { return out };
        let (mut b, mut resume): (Vec<u64>, u32) = (vec![0; 32 * 1024], 0);
        loop {
            let (mut needed, mut n) = (0, 0);
            let bytes = std::slice::from_raw_parts_mut(b.as_mut_ptr() as *mut u8, b.len() * 8);
            let r = EnumServicesStatusExW(m, SC_ENUM_PROCESS_INFO, SERVICE_WIN32, SERVICE_STATE_ALL, Some(bytes), &mut needed, &mut n, Some(&mut resume), None);
            let more = matches!(&r, Err(e) if e.code() == ERROR_MORE_DATA.to_hresult());
            if r.is_err() && !more {
                break;
            }
            for s in std::slice::from_raw_parts(b.as_ptr() as *const ENUM_SERVICE_STATUS_PROCESSW, n as usize) {
                let p = s.ServiceStatusProcess;
                let status = match p.dwCurrentState {
                    SERVICE_RUNNING => Status::Running,
                    SERVICE_STOPPED => Status::Stopped,
                    SERVICE_PAUSED => Status::Paused,
                    _ => Status::Changing,
                };
                out.push(Service { name: s.lpServiceName.to_string().unwrap_or_default(), title: s.lpDisplayName.to_string().unwrap_or_default(), status, pid: p.dwProcessId });
            }
            if !more {
                break;
            }
            if n == 0 {
                b = vec![0; needed as usize / 8 + 1024];
            }
        }
        let _ = CloseServiceHandle(m);
    }
    out.sort_by_key(|s| s.name.to_lowercase());
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    Start,
    Stop,
    Restart,
}
fn plain(name: &str) -> bool {
    !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || "_.-$ @{}".contains(c))
}
fn line(name: &str, what: Order) -> Option<(String, String)> {
    if !plain(name) {
        return None;
    }
    let net = system("net.exe");
    Some(match what {
        Order::Start => (net, format!("start \"{name}\"")),
        Order::Stop => (net, format!("stop \"{name}\" /y")),
        Order::Restart => (system("cmd.exe"), format!("/c \"\"{net}\" stop \"{name}\" /y & \"{net}\" start \"{name}\"\"")),
    })
}
pub fn order(name: &str, what: Order) -> bool {
    line(name, what).is_some_and(|(program, args)| util::run(&program, &args, true))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn windows_has_services() {
        let all = list();
        assert!(all.len() > 50, "{}", all.len());
        let rpc = all.iter().find(|s| s.name.eq_ignore_ascii_case("RpcSs")).unwrap();
        assert!(rpc.status == Status::Running && rpc.pid > 0 && !rpc.title.is_empty());
    }
    #[test]
    fn nothing_but_a_name_reaches_the_command_line() {
        for bad in ["", "a\" & calc & \"", "a|b", "a&b", "a%PATH%", "a>b"] {
            assert_eq!(line(bad, Order::Stop), None, "{bad}");
        }
        let (program, args) = line("WpnUserService_5f3a1", Order::Stop).unwrap();
        assert!(program.ends_with(r"\System32\net.exe") && args == "stop \"WpnUserService_5f3a1\" /y");
    }
}
