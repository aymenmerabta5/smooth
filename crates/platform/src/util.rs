//! Small helpers shared by the other modules.
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::Time::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub fn hwnd(h: isize) -> HWND {
    HWND(h as _)
}
pub fn id(h: HWND) -> isize {
    h.0 as isize
}
/// Text of a fixed-size, zero-terminated buffer.
pub fn text(buf: &[u16]) -> String {
    String::from_utf16_lossy(&buf[..buf.iter().position(|c| *c == 0).unwrap_or(buf.len())])
}
/// Take over a string allocated by COM.
pub fn take(p: PWSTR) -> String {
    unsafe {
        if p.is_null() {
            return String::new();
        }
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as _));
        s
    }
}

/// `%LOCALAPPDATA%\Smooth`, or `SMOOTH_HOME` for tests and portable use.
pub fn data_dir() -> PathBuf {
    if let Some(p) = std::env::var_os("SMOOTH_HOME") {
        return p.into();
    }
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join(smooth_core::APP)
}

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}
const EPOCH: i64 = 11_644_473_600;
/// Seconds of local time for a moment in UTC, daylight saving included.
pub fn to_local(utc: i64) -> i64 {
    unsafe {
        let t = ((utc + EPOCH) * 10_000_000) as u64;
        let ft = FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 };
        let (mut s, mut l, mut out) = (SYSTEMTIME::default(), SYSTEMTIME::default(), FILETIME::default());
        if FileTimeToSystemTime(&ft, &mut s).is_err() || SystemTimeToTzSpecificLocalTime(None, &s, &mut l).is_err() || SystemTimeToFileTime(&l, &mut out).is_err() {
            return utc;
        }
        ((out.dwHighDateTime as u64) << 32 | out.dwLowDateTime as u64) as i64 / 10_000_000 - EPOCH
    }
}
pub fn local_now() -> i64 {
    to_local(now())
}

pub fn reg_u32(root: HKEY, path: &str, name: &str) -> Option<u32> {
    let (mut v, mut n) = (0u32, 4u32);
    unsafe { RegGetValueW(root, &HSTRING::from(path), &HSTRING::from(name), RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as _), Some(&mut n)) }.is_ok().then_some(v)
}
pub fn reg_bytes(root: HKEY, path: &str, name: &str) -> Option<Vec<u8>> {
    let (path, name) = (HSTRING::from(path), HSTRING::from(name));
    unsafe {
        let mut n = 0u32;
        RegGetValueW(root, &path, &name, RRF_RT_ANY, None, None, Some(&mut n)).ok().ok()?;
        let mut v = vec![0u8; n as usize];
        RegGetValueW(root, &path, &name, RRF_RT_ANY, None, Some(v.as_mut_ptr() as _), Some(&mut n)).ok().ok()?;
        v.truncate(n as usize);
        Some(v)
    }
}
/// The names of the keys under a key.
pub fn reg_keys(root: HKEY, path: &str) -> Vec<String> {
    let mut out = vec![];
    unsafe {
        let mut k = HKEY::default();
        if RegOpenKeyExW(root, &HSTRING::from(path), None, KEY_READ, &mut k).is_ok() {
            // No key has a longer name.
            let (mut b, mut n) = ([0u16; 256], 256);
            while RegEnumKeyExW(k, out.len() as u32, Some(PWSTR(b.as_mut_ptr())), &mut n, None, None, None, None).is_ok() {
                out.push(String::from_utf16_lossy(&b[..n as usize]));
                n = 256;
            }
            let _ = RegCloseKey(k);
        }
    }
    out
}
pub fn reg_text(root: HKEY, path: &str, name: &str) -> Option<String> {
    let b = reg_bytes(root, path, name)?;
    Some(text(&b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>()))
}
/// Live host backdrop blur requires Windows 11 (build 22000+).
pub fn win11() -> bool {
    reg_text(HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", "CurrentBuildNumber").and_then(|s| s.parse::<u32>().ok()).is_some_and(|b| b >= 22000)
}
pub fn reg_set_text(root: HKEY, path: &str, name: &str, value: &str) -> Result<()> {
    let v: Vec<u16> = value.encode_utf16().chain([0]).collect();
    unsafe { RegSetKeyValueW(root, &HSTRING::from(path), &HSTRING::from(name), REG_SZ.0, Some(v.as_ptr() as _), v.len() as u32 * 2).ok() }
}
pub fn reg_set_u32(root: HKEY, path: &str, name: &str, value: u32) -> Result<()> {
    unsafe { RegSetKeyValueW(root, &HSTRING::from(path), &HSTRING::from(name), REG_DWORD.0, Some(&value as *const _ as _), 4).ok() }
}
pub fn reg_delete(root: HKEY, path: &str, name: &str) {
    unsafe {
        let _ = RegDeleteKeyValueW(root, &HSTRING::from(path), &HSTRING::from(name));
    }
}

/// Removes a key and everything in it.
pub fn reg_delete_tree(root: HKEY, path: &str) {
    unsafe {
        let _ = RegDeleteTreeW(root, &HSTRING::from(path));
    }
}
/// The old eight-letter form of a path, which has no spaces; the path itself where there is none.
pub fn short_path(p: &std::path::Path) -> String {
    let mut b = [0u16; 1024];
    let n = unsafe { windows::Win32::Storage::FileSystem::GetShortPathNameW(&HSTRING::from(p.as_os_str()), Some(&mut b)) } as usize;
    let long = p.to_string_lossy();
    if n == 0 || n >= b.len() || !long.contains(' ') {
        long.into_owned()
    } else {
        text(&b[..n])
    }
}

/// Whether decimals are written with a comma, as the region settings of Windows have it.
pub fn decimal_comma() -> bool {
    reg_text(HKEY_CURRENT_USER, r"Control Panel\International", "sDecimal").is_some_and(|d| d == ",")
}

/// Choices the user made in Windows that the shell follows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SystemLook {
    pub dark: bool,
    pub transparency: bool,
    pub animations: bool,
    pub h24: bool,
    /// The language Windows is in, one of `i18n::locales`.
    pub language: &'static str,
    /// The accent colour of Windows as `0xrrggbb`. Programs with moving wallpapers can keep it in step with the picture.
    pub accent: Option<u32>,
}
/// The language Windows shows itself in, such as `pl-PL`. The region is set on its own there and says nothing about it.
fn ui_language() -> String {
    language_name(unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() })
}
fn language_name(id: u16) -> String {
    let mut name = [0u16; 85];
    unsafe { windows::Win32::Globalization::LCIDToLocaleName(id as u32, Some(&mut name), 0) };
    text(&name)
}
/// The thread that has the keyboard, or ours when none does.
/// `GetWindowThreadProcessId` returns the thread; its out parameter is the process.
fn foreground_thread() -> u32 {
    unsafe {
        let fg = GetForegroundWindow();
        if !fg.is_invalid() {
            let thread = GetWindowThreadProcessId(fg, None);
            if thread != 0 {
                return thread;
            }
        }
        GetCurrentThreadId()
    }
}

/// The keyboard language in use right now, and whether there is another to switch to. Layouts
/// belong to threads, so this is the foreground thread's, not ours.
pub fn layout_now() -> (String, bool) {
    unsafe {
        let mut all = [windows::Win32::UI::Input::KeyboardAndMouse::HKL::default(); 32];
        let n = GetKeyboardLayoutList(Some(&mut all)).max(0) as usize;
        (language_name(GetKeyboardLayout(foreground_thread()).0 as usize as u16), n > 1)
    }
}
/// Switch to the next keyboard language: ask the given window to install it, the way Win+Space
/// does (the foreground window when `h` is 0, gone, or ours). The new language's name when it
/// was asked for, `None` when there is only one or the ask could not be delivered. Sent to the
/// window, not posted to its thread: pumps that rename thread messages (Chromium's, for one)
/// drop a posted `WM_INPUTLANGCHANGEREQUEST` on the floor.
pub fn cycle_layout_on(h: isize) -> Option<String> {
    unsafe {
        let mut all = [windows::Win32::UI::Input::KeyboardAndMouse::HKL::default(); 32];
        let n = GetKeyboardLayoutList(Some(&mut all)).max(0) as usize;
        if n < 2 {
            return None;
        }
        let own = GetCurrentProcessId();
        let owner_pid = |w: HWND| {
            let mut p = 0;
            if !w.is_invalid() {
                GetWindowThreadProcessId(w, Some(&mut p));
            }
            p
        };
        let given = (h != 0 && IsWindow(Some(hwnd(h))).as_bool()).then(|| hwnd(h));
        let fg = GetForegroundWindow();
        let target = match (given, (!fg.is_invalid() && owner_pid(fg) != own).then_some(fg)) {
            (Some(g), _) if owner_pid(g) != own => g,
            (_, Some(f)) => f,
            (Some(g), None) => g,
            (None, None) => fg,
        };
        if target.is_invalid() {
            return None;
        }
        let thread = match GetWindowThreadProcessId(target, None) {
            0 => foreground_thread(),
            t => t,
        };
        let cur = GetKeyboardLayout(thread);
        let next = match all[..n].iter().position(|b| b.0 == cur.0) {
            Some(at) => all[(at + 1) % n],
            None => all[0],
        };
        // Posted to the window, never sent: a busy target must not hold up the interface
        // thread, and a thread message is dropped by pumps that only dispatch window messages.
        PostMessageW(Some(target), WM_INPUTLANGCHANGEREQUEST, WPARAM(0), LPARAM(next.0 as isize)).is_ok().then(|| language_name(next.0 as usize as u16))
    }
}

/// The languages of the keyboards the user can switch between.
pub fn typed_languages() -> Vec<String> {
    let mut all = [windows::Win32::UI::Input::KeyboardAndMouse::HKL::default(); 32];
    let n = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetKeyboardLayoutList(Some(&mut all)) };
    all.iter().take(n.max(0) as usize).map(|k| language_name(k.0 as usize as u16)).collect()
}
pub fn system_look() -> SystemLook {
    const P: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
    unsafe {
        let mut anim = BOOL(1);
        let _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut anim as *mut _ as _), Default::default());
        let h24 = reg_text(HKEY_CURRENT_USER, r"Control Panel\International", "sShortTime").is_none_or(|f| f.contains('H'));
        SystemLook {
            dark: reg_u32(HKEY_CURRENT_USER, P, "SystemUsesLightTheme") != Some(1),
            transparency: reg_u32(HKEY_CURRENT_USER, P, "EnableTransparency") != Some(0),
            animations: anim.as_bool(),
            h24,
            language: smooth_core::i18n::detect(&ui_language()),
            // Kept as 0xaabbggrr.
            accent: reg_u32(HKEY_CURRENT_USER, r"Software\Microsoft\Windows\DWM", "AccentColor").map(|c| c.swap_bytes() >> 8),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Monitor {
    pub id: isize,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub scale: f32,
    pub primary: bool,
}
pub fn monitors() -> Vec<Monitor> {
    unsafe extern "system" fn add(m: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL {
        unsafe {
            let out = &mut *(l.0 as *mut Vec<Monitor>);
            let mut i = MONITORINFOEXW::default();
            i.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
            if GetMonitorInfoW(m, &mut i as *mut _ as _).as_bool() {
                let (mut dx, mut dy) = (96, 96);
                let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
                let r = i.monitorInfo.rcMonitor;
                out.push(Monitor {
                    id: m.0 as isize,
                    name: text(&i.szDevice),
                    x: r.left,
                    y: r.top,
                    w: r.right - r.left,
                    h: r.bottom - r.top,
                    scale: dx as f32 / 96.0,
                    primary: i.monitorInfo.dwFlags & 1 != 0,
                });
            }
            true.into()
        }
    }
    let mut v: Vec<Monitor> = vec![];
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(add), LPARAM(&mut v as *mut _ as isize));
    }
    v.sort_by_key(|m| (!m.primary, m.x, m.y));
    v
}
pub fn cursor() -> (i32, i32) {
    let mut p = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut p);
    }
    (p.x, p.y)
}
/// Whether a key was pressed since this was last asked, whoever has the keyboard.
pub fn pressed(k: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(k.0 as i32) != 0 }
}
pub fn monitor_at(x: i32, y: i32) -> isize {
    unsafe { MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST).0 as isize }
}

/// Open anything the shell can open: a path, a link, `ms-settings:` pages.
pub fn open(target: &str) -> bool {
    run(target, "", false)
}
pub fn run(target: &str, args: &str, admin: bool) -> bool {
    run_inner(target, args, admin, 0)
}
/// Run as administrator with `owner` (a window of this program, kept since the panel was
/// open) passed to the shell as the owner. The caller captures it before closing anything,
/// and brings it to the front: whether the prompt comes up in the foreground or waits
/// minimized is decided by what has the keyboard, and by whom Windows was told owns this.
pub fn run_admin(target: &str, args: &str, owner: isize) -> bool {
    run_inner(target, args, true, owner)
}
fn run_inner(target: &str, args: &str, admin: bool, owner: isize) -> bool {
    let dir = std::path::Path::new(target).parent().filter(|p| p.is_dir()).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    // An elevated Smooth hands its rights to anything it opens; a plain program keeps the
    // desktop's. Anything that is not a program file keeps the shell's own way of opening it.
    let exe = std::path::Path::new(target);
    if !admin && elevated() && exe.is_file() && exe.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")) && run_plain(target, args, &dir) {
        return true;
    }
    unsafe {
        // Without our foreground window as the owner, Windows takes an elevation for a background
        // request even while we have the keyboard: the prompt then waits minimized on a taskbar
        // button, on the taskbar this program replaces.
        let owner = admin
            .then(|| {
                let ours = |w: HWND| {
                    let mut pid = 0;
                    GetWindowThreadProcessId(w, Some(&mut pid));
                    (!w.is_invalid() && pid == GetCurrentProcessId() && IsWindow(Some(w)).as_bool()).then_some(w)
                };
                // The window the caller kept — ours by then, whoever has the keyboard meanwhile
                // included. Only the foreground is a fallback, for callers that kept none.
                ours(hwnd(owner)).or_else(|| ours(GetForegroundWindow()))
            })
            .flatten();
        let r = ShellExecuteW(owner, if admin { w!("runas") } else { w!("open") }, &HSTRING::from(target), &HSTRING::from(args), &HSTRING::from(dir), SW_SHOWNORMAL);
        r.0 as isize > 32
    }
}
/// Whether this process runs as administrator. Unlike `wins::elevated`, unknown does not count:
/// there a wrong yes only keeps the old launch behavior, while that one guards the clipboard.
pub fn elevated() -> bool {
    use windows::Win32::Security::*;
    unsafe {
        let mut t = HANDLE::default();
        let mut e = TOKEN_ELEVATION::default();
        let mut n = 0;
        let ok = OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t).is_ok()
            && GetTokenInformation(t, TokenElevation, Some(&mut e as *mut _ as _), size_of::<TOKEN_ELEVATION>() as u32, &mut n).is_ok();
        let _ = CloseHandle(t);
        ok && e.TokenIsElevated != 0
    }
}

/// Start a program with the rights of the desktop shell instead of ours. Only sound when we run
/// higher than it does: an elevated Smooth must not hand its elevation to every program it opens.
fn run_plain(target: &str, args: &str, dir: &str) -> bool {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::Security::*;
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(GetShellWindow(), Some(&mut pid));
        let proc = OpenProcess(PROCESS_QUERY_INFORMATION, false, pid).ok().filter(|h| !h.is_invalid());
        let Some(proc) = proc else { return false };
        let mut tok = HANDLE::default();
        let opened = OpenProcessToken(proc, TOKEN_DUPLICATE | TOKEN_QUERY | TOKEN_ASSIGN_PRIMARY | TOKEN_ADJUST_DEFAULT | TOKEN_ADJUST_SESSIONID, &mut tok).is_ok();
        let _ = CloseHandle(proc);
        if !opened {
            return false;
        }
        let mut dup = HANDLE::default();
        let access = TOKEN_DUPLICATE | TOKEN_ASSIGN_PRIMARY | TOKEN_QUERY | TOKEN_ADJUST_DEFAULT | TOKEN_ADJUST_SESSIONID;
        if DuplicateTokenEx(tok, access, None, SecurityImpersonation, TokenPrimary, &mut dup).is_err() {
            let _ = CloseHandle(tok);
            return false;
        }
        let _ = CloseHandle(tok);
        // Down to the shell's rights, whatever they may be today. The label and its SID share one
        // allocation, the SID right behind the struct, as token buffers are laid out.
        let mut sid = vec![0u32; 17]; // SECURITY_MAX_SID_SIZE bytes, word-aligned
        let sid_src = PSID(sid.as_mut_ptr() as *mut _);
        let mut sid_len = (sid.len() * 4) as u32;
        if CreateWellKnownSid(WinMediumLabelSid, None, Some(sid_src), &mut sid_len).is_err() {
            let _ = CloseHandle(dup);
            return false;
        }
        let head = size_of::<TOKEN_MANDATORY_LABEL>();
        let total = head + sid_len as usize;
        let mut buf = vec![0usize; total.div_ceil(8)];
        let base = buf.as_mut_ptr() as *mut u8;
        // SE_GROUP_INTEGRITY_ENABLED, as an integrity label carries.
        let label = TOKEN_MANDATORY_LABEL { Label: SID_AND_ATTRIBUTES { Sid: PSID(base.add(head) as *mut _), Attributes: 0x20 } };
        std::ptr::write(base as *mut TOKEN_MANDATORY_LABEL, label);
        std::ptr::copy_nonoverlapping(sid.as_ptr() as *const u8, base.add(head), sid_len as usize);
        if SetTokenInformation(dup, TokenIntegrityLevel, base as *const _, total as u32).is_err() {
            let _ = CloseHandle(dup);
            return false;
        }
        let line = if args.is_empty() { format!("\"{target}\"") } else { format!("\"{target}\" {args}") };
        let mut cmd: Vec<u16> = line.encode_utf16().chain([0]).collect();
        let mut env: Vec<u16> = vec![];
        for (k, v) in std::env::vars_os() {
            env.extend(k.as_os_str().encode_wide());
            env.push('=' as u16);
            env.extend(v.as_os_str().encode_wide());
            env.push(0);
        }
        env.push(0);
        let cwd = HSTRING::from(dir);
        let si = STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, ..Default::default() };
        let mut pi = PROCESS_INFORMATION::default();
        let at = if dir.is_empty() { PCWSTR::null() } else { PCWSTR(cwd.as_ptr()) };
        let done = CreateProcessAsUserW(
            Some(dup),
            PCWSTR::null(),
            Some(PWSTR(cmd.as_mut_ptr())),
            None,
            None,
            false,
            CREATE_UNICODE_ENVIRONMENT | CREATE_BREAKAWAY_FROM_JOB,
            Some(env.as_ptr() as _),
            at,
            &si,
            &mut pi,
        )
        .is_ok();
        if done {
            let _ = CloseHandle(pi.hProcess);
            let _ = CloseHandle(pi.hThread);
        }
        let _ = CloseHandle(dup);
        done
    }
}

/// Open a file with the program that changes such files.
pub fn edit(path: &str) -> bool {
    unsafe { ShellExecuteW(None, w!("edit"), &HSTRING::from(path), None, None, SW_SHOWNORMAL).0 as isize > 32 }
}
/// Show a file selected in its folder.
pub fn reveal(path: &str) {
    run("explorer.exe", &format!("/select,\"{path}\""), false);
}

/// Bring a window to the front and give it the keyboard.
pub fn foreground(w: HWND) {
    unsafe {
        // Windows grants the right to do so to whoever sent the last input. While some games run it takes no input from
        // programs; then only the way Alt+Tab goes is open.
        let nothing = [INPUT { r#type: INPUT_MOUSE, ..Default::default() }];
        if SendInput(&nothing, size_of::<INPUT>() as i32) == 1 {
            let _ = SetForegroundWindow(w);
        } else {
            SwitchToThisWindow(w, true);
        }
    }
}

pub fn thread(name: &str, f: impl FnOnce() + Send + 'static) {
    let r = std::thread::Builder::new().name(name.into()).stack_size(512 * 1024).spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        f();
    });
    if let Err(e) = r {
        eprintln!("cannot start a thread: {e}");
    }
}

pub fn process_path(pid: u32) -> Option<String> {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let (mut b, mut n) = ([0u16; 1024], 1024u32);
        let r = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n);
        let _ = CloseHandle(p);
        r.ok()?;
        Some(String::from_utf16_lossy(&b[..n as usize]))
    }
}
/// SHA-256 in small hexadecimal letters; empty if Windows cannot say.
pub fn sha256(b: &[u8]) -> String {
    use windows::Win32::Security::Cryptography::*;
    let mut sum = [0u8; 32];
    let ok = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, b, &mut sum) }.is_ok();
    sum.iter().filter(|_| ok).map(|b| format!("{b:02x}")).collect()
}
pub fn file_stem(path: &str) -> String {
    std::path::Path::new(path).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Seconds since the last key press or mouse move.
pub fn idle_seconds() -> u32 {
    unsafe {
        let mut i = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        let _ = GetLastInputInfo(&mut i);
        windows::Win32::System::SystemInformation::GetTickCount().wrapping_sub(i.dwTime) / 1000
    }
}

/// The name Windows gave this computer.
pub fn computer_name() -> String {
    std::env::var("COMPUTERNAME").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| "PC".into())
}

pub fn user_name() -> String {
    use windows::Win32::Security::Authentication::Identity::*;
    unsafe {
        let (mut b, mut n) = ([0u16; 256], 256u32);
        if GetUserNameExW(NameDisplay, Some(PWSTR(b.as_mut_ptr())), &mut n) && n > 0 {
            return text(&b);
        }
    }
    std::env::var("USERNAME").unwrap_or_default()
}

/// One text file to attach to a bug report: versions, settings with secrets kept out, and the
/// last crash if there was one. Window titles are left out on purpose.
pub fn diagnostics() -> String {
    let dir = data_dir();
    let mut out = String::new();
    out.push_str(&format!("{} {} diagnostics\n", smooth_core::APP, env!("CARGO_PKG_VERSION")));
    out.push_str(&format!("generated (unix): {}\nexecutable: {}\ndata folder: {}\n", now(), std::env::current_exe().map_or_else(|_| "?".into(), |p| p.display().to_string()), dir.display()));
    let nt = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    out.push_str(&format!("windows: {} (build {})\n", reg_text(HKEY_LOCAL_MACHINE, nt, "ProductName").unwrap_or_default(), reg_text(HKEY_LOCAL_MACHINE, nt, "CurrentBuildNumber").unwrap_or_default()));
    out.push_str(&format!("elevated: {}, architecture: {}\n", elevated(), std::env::consts::ARCH));
    out.push_str(&format!("taskbar hidden by Smooth: {}\n", crate::taskbar::hidden()));
    out.push_str(&format!("start with Windows: {}\n", reg_text(HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Run", smooth_core::APP).unwrap_or_else(|| "(not set)".into())));
    out.push_str(&format!("screens: {}\n", monitors().iter().map(|m| format!("{} {}x{} @{:.2}x{}", m.name, m.w, m.h, m.scale, if m.primary { ", main" } else { "" })).collect::<Vec<_>>().join("; ")));
    // By field, not by line: arrays spill over many lines in TOML, secrets included.
    let mut cfg = smooth_core::config::Config::load(&dir.join("config.toml"));
    cfg.feeds.calendars.clear();
    cfg.ai.sources.clear();
    cfg.ai.accounts.clear();
    cfg.feeds.github.clear();
    cfg.weather.town = None;
    cfg.general.name.clear();
    out.push_str("\n--- config.toml (private fields cleared) ---\n");
    out.push_str(&cfg.to_text());
    out.push('\n');
    if let Ok(crash) = std::fs::read_to_string(dir.join("crash.txt")) {
        out.push_str("\n--- crash.txt ---\n");
        let all: Vec<char> = crash.chars().collect();
        let tail: String = all.iter().skip(all.len().saturating_sub(4000)).collect();
        out.push_str(&tail);
        out.push('\n');
    }
    if let Ok(rd) = std::fs::read_dir(&dir) {
        let mut files: Vec<String> = rd.flatten().filter_map(|e| Some(format!("{} ({} bytes)", e.file_name().to_string_lossy(), e.metadata().ok()?.len()))).collect();
        files.sort();
        out.push_str(&format!("\ndata folder files: {}\n", files.join(", ")));
    }
    out
}

pub mod session {
    //! Lock, sleep, sign out, restart, shut down.
    use windows::core::*;
    use windows::Win32::Foundation::*;
    use windows::Win32::Security::*;
    use windows::Win32::System::Power::*;
    use windows::Win32::System::Shutdown::*;
    use windows::Win32::System::Threading::*;

    pub fn lock() {
        unsafe {
            let _ = LockWorkStation();
        }
    }
    pub fn sign_out() {
        unsafe {
            let _ = ExitWindowsEx(EWX_LOGOFF, SHTDN_REASON_FLAG_PLANNED);
        }
    }
    fn allow() -> Result<()> {
        unsafe {
            let mut t = HANDLE::default();
            OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut t)?;
            let mut p = TOKEN_PRIVILEGES { PrivilegeCount: 1, ..Default::default() };
            LookupPrivilegeValueW(None, SE_SHUTDOWN_NAME, &mut p.Privileges[0].Luid)?;
            p.Privileges[0].Attributes = SE_PRIVILEGE_ENABLED;
            let r = AdjustTokenPrivileges(t, false, Some(&p), 0, None, None);
            let _ = CloseHandle(t);
            r
        }
    }
    pub fn sleep() {
        let _ = allow();
        std::thread::spawn(|| unsafe { SetSuspendState(false, false, false) });
    }
    pub fn restart() {
        let _ = allow();
        unsafe {
            let _ = ExitWindowsEx(EWX_REBOOT | EWX_RESTARTAPPS, SHTDN_REASON_FLAG_PLANNED);
        }
    }
    pub fn shut_down() {
        let _ = allow();
        unsafe {
            let _ = ExitWindowsEx(EWX_POWEROFF | EWX_HYBRID_SHUTDOWN, SHTDN_REASON_FLAG_PLANNED);
        }
    }
}

/// Hand memory that was freed, but kept at hand by the heaps, back to the system.
pub fn give_back() {
    use windows::Win32::System::Memory::*;
    use windows::Win32::System::SystemServices::*;
    let how = HEAP_OPTIMIZE_RESOURCES_INFORMATION { Version: HEAP_OPTIMIZE_RESOURCES_CURRENT_VERSION, Flags: 0 };
    unsafe {
        let _ = HeapSetInformation(None, HeapOptimizeResources, Some(&how as *const _ as _), size_of_val(&how));
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn knows_the_language_of_windows() {
        let name = super::ui_language();
        assert!(name.len() >= 2 && name.is_ascii(), "{name}");
    }
    #[test]
    fn sums() {
        assert_eq!(super::sha256(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
}
