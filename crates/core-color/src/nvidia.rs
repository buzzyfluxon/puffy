// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


use std::ffi::{CStr, c_char, c_void};
use std::sync::OnceLock;

use windows_sys::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows_sys::w;

use crate::hardware::{Control, Driver};

const INITIALIZE: u32 = 0x0150_E828;
const ENUM_DISPLAY_HANDLE: u32 = 0x9ABD_D40D;
const DISPLAY_NAME: u32 = 0x22A7_8B05;
const GET_DVC: u32 = 0x0E45_002D;
const SET_DVC: u32 = 0x4A82_C2B1;
const GET_HUE: u32 = 0x95B6_4341;
const SET_HUE: u32 = 0xF5A0_F22C;

const OK: i32 = 0;

#[repr(C)]
struct Vibrance {
    version: u32,
    current: i32,
    min: i32,
    max: i32,
    default: i32,
}

#[repr(C)]
struct Hue {
    version: u32,
    current: i32,
    default: i32,
}

const fn version<T>() -> u32 {
    size_of::<T>() as u32 | (1 << 16)
}

type Handle = *mut c_void;

#[derive(Clone, Copy)]
struct Api {
    enumerate: unsafe extern "C" fn(u32, *mut Handle) -> i32,
    name: unsafe extern "C" fn(Handle, *mut c_char) -> i32,
    get_vibrance: Option<unsafe extern "C" fn(Handle, u32, *mut Vibrance) -> i32>,
    set_vibrance: Option<unsafe extern "C" fn(Handle, u32, *mut Vibrance) -> i32>,
    get_hue: Option<unsafe extern "C" fn(Handle, u32, *mut Hue) -> i32>,
    set_hue: Option<unsafe extern "C" fn(Handle, u32, u32) -> i32>,
}

unsafe fn function<F: Copy>(query: Query, id: u32) -> Option<F> {
    const { assert!(size_of::<F>() == size_of::<*const c_void>()) };
    unsafe {
        let found = query(id);
        (!found.is_null()).then(|| std::mem::transmute_copy(&found))
    }
}

type Query = unsafe extern "C" fn(u32) -> *const c_void;

fn load() -> Option<Api> {
    unsafe {
        let library = LoadLibraryExW(
            w!("nvapi64.dll"),
            std::ptr::null_mut(),
            LOAD_LIBRARY_SEARCH_SYSTEM32,
        );
        if library.is_null() {
            return None;
        }
        let query = GetProcAddress(library, c"nvapi_QueryInterface".as_ptr().cast())?;
        let query = std::mem::transmute::<unsafe extern "system" fn() -> isize, Query>(query);
        let initialize: unsafe extern "C" fn() -> i32 = function(query, INITIALIZE)?;
        if initialize() != OK {
            return None;
        }
        Some(Api {
            enumerate: function(query, ENUM_DISPLAY_HANDLE)?,
            name: function(query, DISPLAY_NAME)?,
            get_vibrance: function(query, GET_DVC),
            set_vibrance: function(query, SET_DVC),
            get_hue: function(query, GET_HUE),
            set_hue: function(query, SET_HUE),
        })
    }
}

fn api() -> Result<Api, String> {
    static API: OnceLock<Option<Api>> = OnceLock::new();
    API.get_or_init(load)
        .ok_or_else(|| "The NVIDIA driver could not be reached.".to_owned())
}

fn handle(api: &Api, device: &str) -> Result<Handle, String> {
    for index in 0..64 {
        let mut handle: Handle = std::ptr::null_mut();
        if unsafe { (api.enumerate)(index, &mut handle) } != OK {
            break;
        }
        let mut name = [0_u8; 64];
        if unsafe { (api.name)(handle, name.as_mut_ptr().cast()) } != OK {
            continue;
        }
        if CStr::from_bytes_until_nul(&name).is_ok_and(|n| n.to_bytes() == device.as_bytes()) {
            return Ok(handle);
        }
    }
    Err("The NVIDIA driver doesn't drive this monitor.".to_owned())
}

pub fn read(device: &str) -> Result<Driver, String> {
    let api = api()?;
    let handle = handle(&api, device)?;
    let vibrance = api.get_vibrance.and_then(|get| {
        let mut info = Vibrance {
            version: version::<Vibrance>(),
            current: 0,
            min: 0,
            max: 0,
            default: 0,
        };
        let ok = unsafe { get(handle, 0, &mut info) } == OK;
        (ok && info.min < info.max).then_some(Control {
            current: info.current,
            default: info.default,
            min: info.min,
            max: info.max,
        })
    });
    let hue = api.get_hue.and_then(|get| {
        let mut info = Hue {
            version: version::<Hue>(),
            current: 0,
            default: 0,
        };
        let ok = unsafe { get(handle, 0, &mut info) } == OK;
        ok.then_some(Control {
            current: info.current,
            default: info.default,
            min: 0,
            max: 359,
        })
    });
    if vibrance.is_none() && hue.is_none() {
        return Err("This NVIDIA driver offers neither for this monitor.".to_owned());
    }
    Ok(Driver { vibrance, hue })
}

pub fn set_vibrance(device: &str, value: i32) -> Result<(), String> {
    let api = api()?;
    let handle = handle(&api, device)?;
    let set = api
        .set_vibrance
        .ok_or("This NVIDIA driver can't set digital vibrance.")?;
    let mut info = Vibrance {
        version: version::<Vibrance>(),
        current: value,
        min: 0,
        max: 0,
        default: 0,
    };
    match unsafe { set(handle, 0, &mut info) } {
        OK => Ok(()),
        status => Err(format!(
            "The NVIDIA driver refused the vibrance ({status})."
        )),
    }
}

pub fn set_hue(device: &str, degrees: i32) -> Result<(), String> {
    let api = api()?;
    let handle = handle(&api, device)?;
    let set = api.set_hue.ok_or("This NVIDIA driver can't set the hue.")?;
    match unsafe { set(handle, 0, degrees.rem_euclid(360) as u32) } {
        OK => Ok(()),
        status => Err(format!("The NVIDIA driver refused the hue ({status}).")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn structures_have_the_sizes_the_driver_knows() {
        assert_eq!(version::<Vibrance>(), 0x0001_0014);
        assert_eq!(version::<Hue>(), 0x0001_000C);
    }
}
