// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


use std::ffi::{CStr, c_void};
use std::sync::OnceLock;

use windows_sys::Win32::Foundation::HMODULE;
use windows_sys::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows_sys::Win32::System::Memory::{GetProcessHeap, HeapAlloc, HeapFree};
use windows_sys::w;

use crate::hardware::{Control, Driver};

const OK: i32 = 0;
const SATURATION: i32 = 1 << 2;
const HUE: i32 = 1 << 3;
const IN_USE: i32 = 0x1 | 0x2;

#[repr(C)]
#[derive(Clone, Copy)]
struct AdapterInfo {
    size: i32,
    index: i32,
    udid: [u8; 256],
    bus: i32,
    device: i32,
    function: i32,
    vendor: i32,
    adapter_name: [u8; 256],
    display_name: [u8; 256],
    present: i32,
    exist: i32,
    driver_path: [u8; 256],
    driver_path_ext: [u8; 256],
    pnp: [u8; 256],
    os_display_index: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct DisplayInfo {
    logical: i32,
    physical: i32,
    logical_adapter: i32,
    physical_adapter: i32,
    controller: i32,
    name: [u8; 256],
    manufacturer: [u8; 256],
    kind: i32,
    output: i32,
    connector: i32,
    mask: i32,
    value: i32,
}

type Alloc = unsafe extern "system" fn(i32) -> *mut c_void;

unsafe extern "system" fn alloc(size: i32) -> *mut c_void {
    unsafe { HeapAlloc(GetProcessHeap(), 0, size.max(0) as usize) }
}

#[derive(Clone, Copy)]
struct Api {
    count: unsafe extern "system" fn(*mut i32) -> i32,
    adapters: unsafe extern "system" fn(*mut AdapterInfo, i32) -> i32,
    displays: unsafe extern "system" fn(i32, *mut i32, *mut *mut DisplayInfo, i32) -> i32,
    get: unsafe extern "system" fn(
        i32,
        i32,
        i32,
        *mut i32,
        *mut i32,
        *mut i32,
        *mut i32,
        *mut i32,
    ) -> i32,
    set: unsafe extern "system" fn(i32, i32, i32, i32) -> i32,
}

unsafe fn function<F: Copy>(library: HMODULE, name: &CStr) -> Option<F> {
    const { assert!(size_of::<F>() == size_of::<usize>()) };
    unsafe {
        GetProcAddress(library, name.as_ptr().cast()).map(|found| std::mem::transmute_copy(&found))
    }
}

fn load() -> Option<Api> {
    unsafe {
        let library = LoadLibraryExW(
            w!("atiadlxx.dll"),
            std::ptr::null_mut(),
            LOAD_LIBRARY_SEARCH_SYSTEM32,
        );
        if library.is_null() {
            return None;
        }
        let create: unsafe extern "system" fn(Alloc, i32) -> i32 =
            function(library, c"ADL_Main_Control_Create")?;
        let api = Api {
            count: function(library, c"ADL_Adapter_NumberOfAdapters_Get")?,
            adapters: function(library, c"ADL_Adapter_AdapterInfo_Get")?,
            displays: function(library, c"ADL_Display_DisplayInfo_Get")?,
            get: function(library, c"ADL_Display_Color_Get")?,
            set: function(library, c"ADL_Display_Color_Set")?,
        };
        (create(alloc, 1) == OK).then_some(api)
    }
}

fn api() -> Result<Api, String> {
    static API: OnceLock<Option<Api>> = OnceLock::new();
    API.get_or_init(load)
        .ok_or_else(|| "The AMD driver could not be reached.".to_owned())
}

fn find(api: &Api, device: &str) -> Result<(i32, i32), String> {
    let missing = || "The AMD driver doesn't drive this monitor.".to_owned();
    let mut count = 0;
    if unsafe { (api.count)(&mut count) } != OK || !(1..=256).contains(&count) {
        return Err(missing());
    }
    let mut adapters: Vec<AdapterInfo> = vec![unsafe { std::mem::zeroed() }; count as usize];
    let size = (size_of::<AdapterInfo>() * adapters.len()) as i32;
    if unsafe { (api.adapters)(adapters.as_mut_ptr(), size) } != OK {
        return Err(missing());
    }
    let named = |adapter: &&AdapterInfo| {
        CStr::from_bytes_until_nul(&adapter.display_name)
            .is_ok_and(|name| name.to_bytes() == device.as_bytes())
    };
    for adapter in adapters.iter().filter(named) {
        let (mut number, mut list) = (0, std::ptr::null_mut::<DisplayInfo>());
        let result = unsafe { (api.displays)(adapter.index, &mut number, &mut list, 0) };
        if list.is_null() {
            continue;
        }
        let found = (result == OK)
            .then(|| {
                unsafe { std::slice::from_raw_parts(list, number.clamp(0, 256) as usize) }
                    .iter()
                    .find(|display| {
                        display.value & IN_USE == IN_USE && display.logical_adapter == adapter.index
                    })
                    .map(|display| (adapter.index, display.logical))
            })
            .flatten();
        unsafe { HeapFree(GetProcessHeap(), 0, list.cast()) };
        if let Some(found) = found {
            return Ok(found);
        }
    }
    Err(missing())
}

fn control(api: &Api, (adapter, display): (i32, i32), kind: i32) -> Option<Control> {
    let (mut current, mut default, mut min, mut max, mut step) = (0, 0, 0, 0, 0);
    let ok = unsafe {
        (api.get)(
            adapter,
            display,
            kind,
            &mut current,
            &mut default,
            &mut min,
            &mut max,
            &mut step,
        )
    } == OK;
    (ok && min < max).then_some(Control {
        current,
        default,
        min,
        max,
    })
}

pub fn read(device: &str) -> Result<Driver, String> {
    let api = api()?;
    let at = find(&api, device)?;
    let driver = Driver {
        vibrance: control(&api, at, SATURATION),
        hue: control(&api, at, HUE),
    };
    if driver == Driver::default() {
        return Err("The AMD driver offers neither for this monitor.".to_owned());
    }
    Ok(driver)
}

fn set(device: &str, kind: i32, value: i32) -> Result<(), String> {
    let api = api()?;
    let (adapter, display) = find(&api, device)?;
    match unsafe { (api.set)(adapter, display, kind, value) } {
        OK => Ok(()),
        status => Err(format!("The AMD driver refused the setting ({status}).")),
    }
}

pub fn set_saturation(device: &str, value: i32) -> Result<(), String> {
    set(device, SATURATION, value)
}

pub fn set_hue(device: &str, value: i32) -> Result<(), String> {
    set(device, HUE, value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn structures_have_the_sizes_of_the_sdk() {
        assert_eq!(size_of::<AdapterInfo>(), 1572);
        assert_eq!(size_of::<DisplayInfo>(), 552);
    }
}
