//! Petits utilitaires Win32 : boîtes de dialogue natives, ouverture Shell, clavier, horloge.

use std::path::Path;

pub fn to_wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Lit une chaîne UTF-16 terminée par zéro.
///
/// # Safety
/// `ptr` doit être nul ou pointer vers une chaîne UTF-16 valide terminée par un zéro.
pub unsafe fn wide_ptr_to_string(ptr: *const u16) -> String {
    if ptr.is_null() {
        return String::new();
    }
    unsafe {
        let mut len = 0usize;
        while *ptr.add(len) != 0 {
            len += 1;
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len))
    }
}

pub const MB_YESNO: u32 = 0x4;
pub const MB_ICONQUESTION: u32 = 0x20;
pub const MB_ICONINFORMATION: u32 = 0x40;
pub const MB_ICONERROR: u32 = 0x10;
pub const IDYES: i32 = 6;

pub fn message_box(title: &str, text: &str, flags: u32) -> i32 {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW;
        let title = to_wide(title);
        let text = to_wide(text);
        unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), flags) as i32 }
    }
    #[cfg(not(windows))]
    {
        let _ = (title, text, flags);
        0
    }
}

/// Ouvre une cible via ShellExecuteW (`open` par défaut, verbe `runas` pour élever).
pub fn shell_open(target: &str, params: Option<&str>, verb: Option<&str>, show: i32) -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        let verb = verb.map(to_wide);
        let target = to_wide(target);
        let params = params.map(to_wide);
        unsafe {
            let instance = ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ref().map_or(std::ptr::null(), |v| v.as_ptr()),
                target.as_ptr(),
                params.as_ref().map_or(std::ptr::null(), |p| p.as_ptr()),
                std::ptr::null(),
                show,
            );
            instance as isize > 32
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (target, params, verb, show);
        false
    }
}

pub fn open_folder(path: &Path) -> bool {
    let _ = std::fs::create_dir_all(path);
    shell_open(&path.to_string_lossy(), None, None, 1)
}

pub fn open_url(url: &str) -> bool {
    shell_open(url, None, None, 1)
}

pub fn is_key_down(vk: i32) -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
        unsafe { (GetAsyncKeyState(vk) as u16 & 0x8000) != 0 }
    }
    #[cfg(not(windows))]
    {
        let _ = vk;
        false
    }
}

pub const VK_SHIFT: i32 = 0x10;
pub const VK_CONTROL: i32 = 0x11;

pub fn co_init() {
    #[cfg(windows)]
    {
        use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
    }
}

/// Horodatage local `yyyy-MM-dd_HH-mm-ss` (même format que les sauvegardes existantes).
pub fn local_timestamp() -> String {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::SYSTEMTIME;
        use windows_sys::Win32::System::SystemInformation::GetLocalTime;
        unsafe {
            let mut st: SYSTEMTIME = std::mem::zeroed();
            GetLocalTime(&mut st);
            format!(
                "{:04}-{:02}-{:02}_{:02}-{:02}-{:02}",
                st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute, st.wSecond
            )
        }
    }
    #[cfg(not(windows))]
    {
        "1970-01-01_00-00-00".to_owned()
    }
}

/// Suffixe unique court pour les fichiers temporaires (pid + nanosecondes).
pub fn unique_suffix() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{:x}{:x}", std::process::id(), nanos)
}

/// Échelle DPI du système (1.0 à 100 %).
pub fn system_dpi_scale() -> f32 {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::HiDpi::GetDpiForSystem;
        unsafe {
            let dpi = GetDpiForSystem();
            if dpi > 0 { dpi as f32 / 96.0 } else { 1.0 }
        }
    }
    #[cfg(not(windows))]
    {
        1.0
    }
}

/// Position centrale pour une fenêtre de taille logique `width` x `height`.
pub fn centered_position(width: f32, height: f32) -> [f32; 2] {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN,
        };
        unsafe {
            let scale = system_dpi_scale();
            let screen_w = GetSystemMetrics(SM_CXSCREEN) as f32;
            let screen_h = GetSystemMetrics(SM_CYSCREEN) as f32;
            let w = width * scale;
            let h = height * scale;
            [
                ((screen_w - w) / 2.0).max(0.0) / scale,
                ((screen_h - h) / 2.0).max(0.0) / scale,
            ]
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (width, height);
        [100.0, 100.0]
    }
}
