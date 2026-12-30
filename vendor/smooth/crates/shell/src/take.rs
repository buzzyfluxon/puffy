use crate::jobs::{Link, Msg};
use smooth_platform::util::{cursor, thread};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::System::Com::*;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Ole::*;
use windows::Win32::System::SystemServices::{MK_LBUTTON, MK_MBUTTON, MK_RBUTTON, MODIFIERKEYS_FLAGS};
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_SWAPBUTTON};

pub enum Load {
    Files(Vec<String>),
    Text(String),
}

pub static OURS: AtomicBool = AtomicBool::new(false);

#[implement(IDropSource)]
struct Source;
impl IDropSource_Impl for Source_Impl {
    fn QueryContinueDrag(&self, esc: BOOL, keys: MODIFIERKEYS_FLAGS) -> HRESULT {
        if esc.as_bool() || keys.contains(MK_RBUTTON) || keys.contains(MK_MBUTTON) {
            DRAGDROP_S_CANCEL
        } else if !keys.contains(MK_LBUTTON) {
            DRAGDROP_S_DROP
        } else {
            S_OK
        }
    }
    fn GiveFeedback(&self, _: DROPEFFECT) -> HRESULT {
        DRAGDROP_S_USEDEFAULTCURSORS
    }
}

pub fn start(link: &Link, load: Load) -> bool {
    let link = link.clone();
    let ui = unsafe { GetCurrentThreadId() };
    OURS.store(true, Relaxed);
    let eyes = link.clone();
    let run = move || unsafe {
        let ole = OleInitialize(None);
        let me = GetCurrentThreadId();
        let shared = AttachThreadInput(me, ui, true).as_bool();
        let done = drag(&load);
        if shared {
            let _ = AttachThreadInput(me, ui, false);
        }
        OURS.store(false, Relaxed);
        link.send(Msg::Taken(done.unwrap_or(false)));
        if ole.is_ok() {
            OleUninitialize();
        }
    };
    let ok = std::thread::Builder::new().name("drag".into()).spawn(run).is_ok();
    if ok {
        thread("pointer", move || watch(&eyes));
    } else {
        OURS.store(false, Relaxed);
    }
    ok
}

fn watch(link: &Link) {
    let mut was = None;
    while OURS.load(Relaxed) {
        if unsafe { DwmFlush() }.is_err() {
            std::thread::sleep(Duration::from_millis(8));
        }
        let at = Some(cursor());
        if at != was {
            was = at;
            link.send(Msg::Dragged);
        }
    }
}

unsafe fn drag(load: &Load) -> Result<bool> {
    unsafe {
        let data = match load {
            Load::Files(f) => files(f)?,
            Load::Text(t) => text(t)?,
        };
        let button = if GetSystemMetrics(SM_SWAPBUTTON) != 0 { VK_RBUTTON } else { VK_LBUTTON };
        if GetAsyncKeyState(button.0 as i32) >= 0 {
            return Ok(false);
        }
        let source: IDropSource = Source.into();
        let mut effect = DROPEFFECT_NONE;
        let r = DoDragDrop(&data, &source, DROPEFFECT_COPY, &mut effect);
        Ok(r == DRAGDROP_S_DROP && effect != DROPEFFECT_NONE)
    }
}

unsafe fn files(f: &[String]) -> Result<IDataObject> {
    unsafe {
        let id = |p: &String| ILCreateFromPathW(&HSTRING::from(p.replace('/', "\\"))) as *const Common::ITEMIDLIST;
        let ids: Vec<_> = f.iter().map(id).filter(|p| !p.is_null()).collect();
        if ids.is_empty() {
            return Err(E_FAIL.into());
        }
        let all = SHCreateShellItemArrayFromIDLists(&ids);
        ids.iter().for_each(|p| ILFree(Some(*p)));
        all?.BindToHandler(None, &BHID_DataObject)
    }
}
unsafe fn text(t: &str) -> Result<IDataObject> {
    unsafe {
        let data: IDataObject = SHCreateDataObject(None, None, None)?;
        let b: Vec<u16> = t.encode_utf16().chain([0]).collect();
        let g = GlobalAlloc(GMEM_MOVEABLE, b.len() * 2)?;
        let p = GlobalLock(g) as *mut u16;
        if p.is_null() {
            return Err(E_OUTOFMEMORY.into());
        }
        std::ptr::copy_nonoverlapping(b.as_ptr(), p, b.len());
        let _ = GlobalUnlock(g);
        let format = FORMATETC { cfFormat: CF_UNICODETEXT.0, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 };
        let medium = STGMEDIUM { tymed: TYMED_HGLOBAL.0 as u32, u: STGMEDIUM_0 { hGlobal: g }, ..Default::default() };
        data.SetData(&format, &medium, true)?;
        Ok(data)
    }
}
