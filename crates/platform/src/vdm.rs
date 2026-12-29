//! The virtual desktops Windows shows: which there are, which one is showing, and moving
//! between them.
//!
//! Listing, switching, creating and removing desktops has no public interface; it goes through
//! the immersive shell's internal manager, whose own interface id (and one method position)
//! changed in Windows 24H2. The tables below are the ones in use by build, and everything fails
//! quietly to "not available" on a build they do not fit. Moving a window uses the documented
//! `IVirtualDesktopManager`.
//!
//! Call only from the interface thread, whose COM apartment owns the cached manager, exactly as
//! `wins::on_current_desktop` does. The manager dies with Explorer, so a failure forgets it and
//! the next call asks again (at most once in a while, so an unsupported build costs nothing).
use crate::util::{hwnd, reg_text};
use smooth_core::desktops::Desktop;
use std::cell::RefCell;
use std::ffi::c_void;
use windows::core::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::Shell::{IVirtualDesktopManager, VirtualDesktopManager};

fn guid(a: u32, b: u16, c: u16, d: [u8; 8]) -> GUID {
    GUID { data1: a, data2: b, data3: c, data4: d }
}

const CLSID_IMMERSIVE_SHELL: GUID = GUID::from_u128(0xC2F03A33_21F5_47FA_B4BB_156362A2F239);
const CLSID_MANAGER_INTERNAL: GUID = GUID::from_u128(0xC5E0CDCA_7B6E_41B2_9FC4_D93975CC467B);

fn windows_build() -> u32 {
    static BUILD: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *BUILD
        .get_or_init(|| reg_text(windows::Win32::System::Registry::HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", "CurrentBuildNumber").and_then(|s| s.parse().ok()).unwrap_or(0))
}

fn windows_ubr() -> u32 {
    static UBR: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *UBR.get_or_init(|| reg_text(windows::Win32::System::Registry::HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", "UBR").and_then(|s| s.parse().ok()).unwrap_or(0))
}

/// The interface ids and method positions of one generation of Windows. Only the generations
/// whose layout is known exactly are listed; the ones in between (early Windows 11, whose
/// calls take an extra monitor argument) are left out rather than called wrongly.
struct Gen {
    manager: GUID,
    desktop: GUID,
    created_at: usize,
    removed_at: usize,
    find_at: usize,
    get_name_at: Option<usize>,
}

fn gen() -> Option<Gen> {
    let modern = |created_at, removed_at, find_at| Gen {
        manager: guid(0x53F5CA0B, 0x158F, 0x4124, [0x90, 0x0C, 0x05, 0x71, 0x58, 0x06, 0x0B, 0x27]),
        desktop: guid(0x3F07F4BE, 0xB107, 0x441A, [0xAF, 0x0F, 0x39, 0xD8, 0x25, 0x29, 0x07, 0x2C]),
        created_at,
        removed_at,
        find_at,
        get_name_at: Some(5),
    };
    let build = windows_build();
    let ubr = windows_ubr();
    if build >= 26100 {
        // 24H2 and later: one extra method before CreateDesktopW.
        Some(modern(11, 13, 14))
    } else if build > 22631 || build == 22631 && ubr >= 3085 || build == 22621 && ubr >= 3085 {
        // The 24H2 interface ids with the older layout (patched 23H2 included).
        Some(modern(10, 12, 13))
    } else if build == 22631 || build == 22621 && ubr >= 2215 {
        Some(Gen {
            manager: guid(0xA3175F2D, 0x239C, 0x4BD2, [0x8A, 0xA0, 0xEE, 0xBA, 0x8B, 0x0B, 0x13, 0x8E]),
            desktop: guid(0x3F07F4BE, 0xB107, 0x441A, [0xAF, 0x0F, 0x39, 0xD8, 0x25, 0x29, 0x07, 0x2C]),
            created_at: 10,
            removed_at: 12,
            find_at: 13,
            get_name_at: Some(5),
        })
    } else if build >= 20348 {
        None
    } else {
        // Windows 10: no desktop names in the interface, one fewer method after create.
        Some(Gen {
            manager: guid(0xF31574D6, 0xB682, 0x4CDC, [0xBD, 0x56, 0x18, 0x27, 0x86, 0x0A, 0xBE, 0xC6]),
            desktop: guid(0xFF72FFDD, 0xBE7E, 0x43FC, [0x9C, 0x03, 0xAD, 0x81, 0x68, 0x1E, 0x88, 0xE4]),
            created_at: 10,
            removed_at: 11,
            find_at: 12,
            get_name_at: None,
        })
    }
}

// The method positions, with the three of IUnknown first.
const M_GET_CURRENT: usize = 6;
const M_GET_DESKTOPS: usize = 7;
const M_SWITCH: usize = 9;
const D_GET_ID: usize = 4;
const A_GET_COUNT: usize = 3;
const A_GET_AT: usize = 4;
const S_QUERY_SERVICE: usize = 3;
const RELEASE: usize = 2;

/// One COM object we own, released when dropped.
struct Raw(*mut c_void);

impl Drop for Raw {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                call::<unsafe extern "system" fn(*mut c_void) -> u32>(self.0, RELEASE)(self.0);
            }
        }
    }
}

unsafe fn call<F: Copy>(obj: *mut c_void, at: usize) -> F {
    unsafe {
        let vtbl = *(obj as *const *const c_void) as *const *const c_void;
        let slot = *vtbl.add(at);
        std::mem::transmute_copy(&slot)
    }
}

struct Cache {
    manager: Option<*mut c_void>,
    /// Tick of the next attempt after a failure.
    retry_at: u64,
}

thread_local! {
    static CACHE: RefCell<Cache> = const { RefCell::new(Cache { manager: None, retry_at: 0 }) };
}

fn forget() {
    CACHE.with_borrow_mut(|c| {
        if let Some(p) = c.manager.take() {
            drop(Raw(p));
        }
        c.retry_at = unsafe { GetTickCount64() } + 30_000;
    });
}

/// The internal manager, asked of the immersive shell. `None` on a build it does not fit, and
/// while an attempt is still too recent.
fn manager() -> Option<*const c_void> {
    // The interface thread runs in its own apartment; a thread that does not still needs one
    // before the shell can be asked anything.
    thread_local! {
        static APARTMENT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }
    APARTMENT.with(|a| {
        if !a.get() {
            a.set(true);
            unsafe {
                let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            }
        }
    });
    CACHE.with_borrow_mut(|c| -> Option<*const c_void> {
        if let Some(p) = c.manager {
            return Some(p as *const c_void);
        }
        if unsafe { GetTickCount64() } < c.retry_at {
            return None;
        }
        c.retry_at = unsafe { GetTickCount64() } + 30_000;
        // A local server (Explorer), so any context: in-process only would not be registered.
        let shell: IUnknown = match unsafe { CoCreateInstance(&CLSID_IMMERSIVE_SHELL, None, CLSCTX_ALL) } {
            Ok(s) => s,
            Err(_) => return None,
        };
        // The shell is a service provider, but through its own interface pointer: the three
        // slots after IUnknown on the plain object are somebody else's methods.
        let provider = shell.cast::<IServiceProvider>().ok()?;
        let raw_shell = provider.as_raw();
        std::mem::forget(provider);
        drop(shell);
        let mut out: *mut c_void = std::ptr::null_mut();
        let g = gen()?;
        let hr = unsafe {
            call::<unsafe extern "system" fn(*mut c_void, *const GUID, *const GUID, *mut *mut c_void) -> HRESULT>(raw_shell, S_QUERY_SERVICE)(raw_shell, &CLSID_MANAGER_INTERNAL, &g.manager, &mut out)
        };
        let ok = hr.is_ok();
        drop(Raw(raw_shell));
        if ok && !out.is_null() {
            c.manager = Some(out);
            Some(out as *const c_void)
        } else {
            None
        }
    })
}

fn text_of(raw: *mut c_void) -> String {
    if raw.is_null() {
        return String::new();
    }
    let s: HSTRING = unsafe { std::mem::transmute_copy(&raw) };
    let out = s.to_string();
    drop(s); // frees the string it owns
    out
}

fn format_guid(g: &GUID) -> String {
    format!(
        "{{{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}}}",
        g.data1, g.data2, g.data3, g.data4[0], g.data4[1], g.data4[2], g.data4[3], g.data4[4], g.data4[5], g.data4[6], g.data4[7]
    )
}

fn parse_guid(text: &str) -> Option<GUID> {
    let hex: String = text.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    if hex.len() != 32 {
        return None;
    }
    let n = |a: std::ops::Range<usize>| u64::from_str_radix(&hex[a], 16).ok();
    Some(guid(
        n(0..8)? as u32,
        n(8..12)? as u16,
        n(12..16)? as u16,
        [n(16..18)? as u8, n(18..20)? as u8, n(20..22)? as u8, n(22..24)? as u8, n(24..26)? as u8, n(26..28)? as u8, n(28..30)? as u8, n(30..32)? as u8],
    ))
}

fn desktop_id(obj: *mut c_void) -> Option<String> {
    let mut g = GUID::default();
    let hr = unsafe { call::<unsafe extern "system" fn(*mut c_void, *mut GUID) -> HRESULT>(obj, D_GET_ID)(obj, &mut g) };
    hr.is_ok().then(|| format_guid(&g))
}

fn desktop_name(obj: *mut c_void, id: &str) -> String {
    // Not every generation has names in the interface; there the registry below is all there is.
    if let Some(at) = gen().and_then(|g| g.get_name_at) {
        let mut raw: *mut c_void = std::ptr::null_mut();
        let hr = unsafe { call::<unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT>(obj, at)(obj, &mut raw) };
        let _ = hr;
        let named = text_of(raw);
        if !named.trim().is_empty() {
            return named;
        }
    }
    // Windows keeps the name the user gave a desktop in the registry, under its GUID.
    let base = r"Software\Microsoft\Windows\CurrentVersion\Explorer\VirtualDesktops\Desktops";
    for key in [id.to_string(), id.trim_matches(|c| c == '{' || c == '}').to_string()] {
        if let Some(n) = reg_text(HKEY_CURRENT_USER, &format!("{base}\\{key}"), "Name") {
            if !n.trim().is_empty() {
                return n;
            }
        }
    }
    String::new()
}

fn find_desktop(manager: *mut c_void, id: &str) -> Option<Raw> {
    let g = parse_guid(id)?;
    let mut out: *mut c_void = std::ptr::null_mut();
    let at = gen()?.find_at;
    let hr = unsafe { call::<unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT>(manager, at)(manager, &g, &mut out) };
    (!out.is_null() && hr.is_ok()).then(|| Raw(out))
}

/// Every desktop in order, and the one showing. `None` where they cannot be asked.
pub fn list() -> Option<(Vec<Desktop>, String)> {
    let manager = manager()? as *mut c_void;
    let g = gen()?;
    let mut array: *mut c_void = std::ptr::null_mut();
    let hr = unsafe { call::<unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT>(manager, M_GET_DESKTOPS)(manager, &mut array) };
    if hr.is_err() || array.is_null() {
        forget();
        return None;
    }
    let array = Raw(array);
    let mut count = 0u32;
    let hr = unsafe { call::<unsafe extern "system" fn(*mut c_void, *mut u32) -> HRESULT>(array.0, A_GET_COUNT)(array.0, &mut count) };
    if hr.is_err() || count > 64 {
        forget();
        return None;
    }
    let mut out: Vec<Desktop> = vec![];
    for i in 0..count {
        let mut item: *mut c_void = std::ptr::null_mut();
        let hr = unsafe { call::<unsafe extern "system" fn(*mut c_void, u32, *const GUID, *mut *mut c_void) -> HRESULT>(array.0, A_GET_AT)(array.0, i, &g.desktop, &mut item) };
        if hr.is_err() || item.is_null() {
            continue;
        }
        let one = Raw(item);
        let Some(id) = desktop_id(one.0) else { continue };
        let name = desktop_name(one.0, &id);
        out.push(Desktop { id, name });
    }
    if out.is_empty() {
        forget();
        return None;
    }
    let mut current_ptr: *mut c_void = std::ptr::null_mut();
    let hr = unsafe { call::<unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT>(manager, M_GET_CURRENT)(manager, &mut current_ptr) };
    let current = if hr.is_ok() && !current_ptr.is_null() {
        let cur = Raw(current_ptr);
        desktop_id(cur.0).unwrap_or_default()
    } else {
        String::new()
    };
    Some((out, current))
}

/// Show this desktop.
pub fn switch(id: &str) -> bool {
    let Some(manager) = manager().map(|p| p as *mut c_void) else { return false };
    // An id that is no desktop (a pinned window's, for one) is not a reason to forget the manager.
    let Some(target) = find_desktop(manager, id) else { return false };
    let hr = unsafe { call::<unsafe extern "system" fn(*mut c_void, *mut c_void) -> HRESULT>(manager, M_SWITCH)(manager, target.0) };
    if hr.is_err() {
        forget();
    }
    hr.is_ok()
}

/// A new desktop at the end, showing nothing yet.
pub fn create() -> bool {
    let Some(manager) = manager().map(|p| p as *mut c_void) else { return false };
    let mut out: *mut c_void = std::ptr::null_mut();
    let Some(g) = gen() else { return false };
    let hr = unsafe { call::<unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT>(manager, g.created_at)(manager, &mut out) };
    if !out.is_null() {
        drop(Raw(out));
    }
    if hr.is_err() {
        forget();
    }
    hr.is_ok()
}

/// Take a desktop away; its windows land on `fallback` (another desktop of the list).
pub fn remove(id: &str, fallback: &str) -> bool {
    let Some(manager) = manager().map(|p| p as *mut c_void) else { return false };
    let (Some(target), Some(other)) = (find_desktop(manager, id), find_desktop(manager, fallback)) else { return false };
    let Some(g) = gen() else { return false };
    let at = g.removed_at;
    let hr = unsafe { call::<unsafe extern "system" fn(*mut c_void, *mut c_void, *mut c_void) -> HRESULT>(manager, at)(manager, target.0, other.0) };
    if hr.is_err() {
        forget();
    }
    hr.is_ok()
}

// The documented manager, for where a window already is and moving it there.

thread_local! {
    static PUBLIC: RefCell<Option<Option<IVirtualDesktopManager>>> = const { RefCell::new(None) };
}

fn public() -> Option<IVirtualDesktopManager> {
    PUBLIC.with_borrow_mut(|m| {
        if m.is_none() {
            *m = Some(unsafe { CoCreateInstance(&VirtualDesktopManager, None, CLSCTX_INPROC_SERVER).ok() });
        }
        m.as_ref().and_then(|o| o.as_ref()).cloned()
    })
}

/// The desktop a window is on, by its GUID as text.
pub fn window_desktop(h: isize) -> Option<String> {
    let m = public()?;
    let g = unsafe { m.GetWindowDesktopId(hwnd(h)).ok()? };
    Some(format_guid(&g))
}

const CLSID_VIEW_COLLECTION: GUID = GUID::from_u128(0x1841C6D7_4F9D_42C0_AF41_8747538F10E5);
const M_MOVE_VIEW: usize = 4;
const V_GET_VIEW_FOR_HWND: usize = 6;

thread_local! {
    static VIEWS: RefCell<Option<*mut c_void>> = const { RefCell::new(None) };
    static VIEWS_RETRY: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// The shell's collection of window views, asked of the immersive shell like the manager.
fn view_collection() -> Option<*mut c_void> {
    if let Some(p) = VIEWS.with_borrow(|v| *v) {
        return Some(p);
    }
    if unsafe { GetTickCount64() } < VIEWS_RETRY.with(|r| r.get()) {
        return None;
    }
    VIEWS_RETRY.with(|r| r.set(unsafe { GetTickCount64() } + 30_000));
    let shell: IUnknown = unsafe { CoCreateInstance(&CLSID_IMMERSIVE_SHELL, None, CLSCTX_ALL).ok()? };
    let provider = shell.cast::<IServiceProvider>().ok()?;
    let raw = provider.as_raw();
    std::mem::forget(provider);
    drop(shell);
    let mut out: *mut c_void = std::ptr::null_mut();
    let hr = unsafe {
        call::<unsafe extern "system" fn(*mut c_void, *const GUID, *const GUID, *mut *mut c_void) -> HRESULT>(raw, S_QUERY_SERVICE)(raw, &CLSID_VIEW_COLLECTION, &CLSID_VIEW_COLLECTION, &mut out)
    };
    drop(Raw(raw));
    if hr.is_ok() && !out.is_null() {
        VIEWS.with_borrow_mut(|v| *v = Some(out));
        Some(out)
    } else {
        None
    }
}

fn forget_views() {
    if let Some(p) = VIEWS.with_borrow_mut(|v| v.take()) {
        drop(Raw(p));
    }
    VIEWS_RETRY.with(|r| r.set(unsafe { GetTickCount64() } + 30_000));
}

/// Put a window on another desktop. The documented call refuses outright on some builds
/// (access denied for windows that are not its own), so the shell's view of the window is
/// moved instead, which is what Task View itself does.
pub fn move_window(h: isize, id: &str) -> bool {
    if let Some(manager) = manager().map(|p| p as *mut c_void) {
        if let (Some(views), Some(target)) = (view_collection(), find_desktop(manager, id)) {
            let mut view: *mut c_void = std::ptr::null_mut();
            let hr = unsafe { call::<unsafe extern "system" fn(*mut c_void, windows::Win32::Foundation::HWND, *mut *mut c_void) -> HRESULT>(views, V_GET_VIEW_FOR_HWND)(views, hwnd(h), &mut view) };
            if hr.is_ok() && !view.is_null() {
                let view = Raw(view);
                let hr = unsafe { call::<unsafe extern "system" fn(*mut c_void, *mut c_void, *mut c_void) -> HRESULT>(manager, M_MOVE_VIEW)(manager, view.0, target.0) };
                if hr.is_ok() {
                    return true;
                }
            } else {
                forget_views();
            }
        }
    }
    let (Some(m), Some(g)) = (public(), parse_guid(id)) else { return false };
    unsafe { m.MoveWindowToDesktop(hwnd(h), &g).is_ok() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_class_ids_are_what_they_say() {
        assert_eq!(format_guid(&CLSID_IMMERSIVE_SHELL), "{C2F03A33-21F5-47FA-B4BB-156362A2F239}");
        assert_eq!(format_guid(&CLSID_MANAGER_INTERNAL), "{C5E0CDCA-7B6E-41B2-9FC4-D93975CC467B}");
    }

    #[test]
    fn guid_text_round_trip() {
        let g = parse_guid("{A1B2C3D4-1111-2222-3333-444455556666}").unwrap();
        assert_eq!(format_guid(&g), "{A1B2C3D4-1111-2222-3333-444455556666}");
        assert!(parse_guid("junk").is_none());
    }

    #[test]
    #[ignore = "moves a real window with the public manager of this machine"]
    fn a_window_moves_by_the_public_manager() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        let (all, current) = list().expect("desktops");
        assert!(all.len() > 1, "need a second desktop to move to");
        let other = all.iter().find(|d| !d.same(&current)).unwrap().id.clone();
        let dir = format!(r"E:\Temp\opencode\vdtest{}", std::process::id());
        std::fs::create_dir_all(&dir).unwrap();
        let child = std::process::Command::new("explorer.exe").arg(&dir).spawn().unwrap();
        let hwnd = {
            let mut found = 0isize;
            let tag: String = dir.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
            for _ in 0..50 {
                std::thread::sleep(std::time::Duration::from_millis(100));
                found = crate::wins::Lister::default().list().iter().find(|w| w.title.contains("vdtest")).map(|w| w.hwnd).unwrap_or(0);
                let _ = &tag;
                if found != 0 {
                    break;
                }
            }
            found
        };
        assert_ne!(hwnd, 0, "explorer window appeared");
        let before = window_desktop(hwnd).expect("its desktop");
        println!("before {before} current {current} other {other}");
        assert!(move_window(hwnd, &other), "the window moved");
        std::thread::sleep(std::time::Duration::from_millis(400));
        let after = window_desktop(hwnd);
        println!("after {after:?}");
        assert!(move_window(hwnd, &current), "and back");
        assert!(after.is_some_and(|d| smooth_core::desktops::norm(&d) == smooth_core::desktops::norm(&other)));
        crate::wins::close(hwnd);
        let _ = child;
    }

    #[test]
    #[ignore = "asks the immersive shell of this machine for its desktops"]
    fn the_desktops_of_this_machine() {
        let (all, current) = list().expect("the internal manager answers");
        assert!(!all.is_empty());
        assert!(all.iter().any(|d| d.same(&current)), "the showing one is in the list");
        println!("desktops: {all:?} current {current}");
        for d in &all {
            assert!(parse_guid(&d.id).is_some());
        }
        // A fresh desktop can be made and taken away again, leaving things as they were.
        assert!(create());
        let (grown, _) = list().unwrap();
        assert_eq!(grown.len(), all.len() + 1);
        let fresh = grown.last().unwrap().clone();
        let fallback = all.first().unwrap().id.clone();
        assert!(remove(&fresh.id, &fallback));
        let (back, _) = list().unwrap();
        assert_eq!(back.len(), all.len());
    }
}
