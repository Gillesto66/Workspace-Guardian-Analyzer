//! Fenêtres principales des applications : celles que montrerait la barre des tâches.

use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM, TRUE};
use windows_sys::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowExW, GetForegroundWindow, GetWindow, GetWindowLongW,
    GetWindowTextLengthW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, PostMessageW,
    GWL_EXSTYLE, GW_OWNER, WM_CLOSE, WS_EX_TOOLWINDOW,
};

use wg_domain::toolkit::memory::WindowState;

pub struct AppWindow {
    handle: HWND,
    pub pid: u32,
    pub state: WindowState,
}

pub fn app_windows() -> Vec<AppWindow> {
    let mut windows: Vec<AppWindow> = Vec::new();
    // SAFETY : `collect` n'est appelée que pendant `EnumWindows`, avec le pointeur vers `windows`, qui
    // vit plus longtemps que l'appel et n'est pas utilisé autrement pendant ce temps.
    unsafe { EnumWindows(Some(collect), std::ptr::from_mut(&mut windows) as LPARAM) };
    windows
}

/// Demande de fermeture normale, comme un clic sur la croix : l'application peut proposer d'enregistrer.
pub fn request_close(window: &AppWindow) {
    // SAFETY : message sans pointeur ; un handle de fenêtre périmé est refusé par Windows.
    unsafe { PostMessageW(window.handle, WM_CLOSE, 0, 0) };
}

unsafe extern "system" fn collect(handle: HWND, parameter: LPARAM) -> BOOL {
    // SAFETY : voir `app_windows`.
    let windows = unsafe { &mut *(parameter as *mut Vec<AppWindow>) };
    if is_main_window(handle) {
        let state = if handle == unsafe { GetForegroundWindow() } {
            WindowState::Foreground
        } else if unsafe { IsIconic(handle) } != 0 {
            WindowState::Minimized
        } else {
            WindowState::Visible
        };
        windows.push(AppWindow {
            handle,
            pid: owner_pid(handle),
            state,
        });
    }
    TRUE
}

fn is_main_window(handle: HWND) -> bool {
    let mut cloaked = 0_u32;
    // SAFETY : handle fourni par `EnumWindows` ; `cloaked` a la taille attendue par DWMWA_CLOAKED. Une
    // fenêtre « cloaked » (application du Store suspendue, autre bureau virtuel) est invisible.
    unsafe {
        DwmGetWindowAttribute(
            handle,
            DWMWA_CLOAKED as u32,
            std::ptr::from_mut(&mut cloaked).cast(),
            size_of::<u32>() as u32,
        );
        IsWindowVisible(handle) != 0
            && GetWindow(handle, GW_OWNER).is_null()
            && GetWindowTextLengthW(handle) > 0
            && GetWindowLongW(handle, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW == 0
            && cloaked == 0
    }
}

/// Une application du Store est affichée dans un cadre appartenant à `ApplicationFrameHost.exe` ; son vrai
/// processus est celui de la fenêtre `CoreWindow` contenue dans ce cadre.
fn owner_pid(handle: HWND) -> u32 {
    let frame_pid = window_pid(handle);
    let class: Vec<u16> = "Windows.UI.Core.CoreWindow\0".encode_utf16().collect();
    // SAFETY : `class` est une chaîne UTF-16 terminée par zéro, valide pendant l'appel.
    let core = unsafe {
        FindWindowExW(
            handle,
            std::ptr::null_mut(),
            class.as_ptr(),
            std::ptr::null(),
        )
    };
    if core.is_null() {
        frame_pid
    } else {
        window_pid(core)
    }
}

fn window_pid(handle: HWND) -> u32 {
    let mut pid = 0_u32;
    // SAFETY : `pid` est valide en écriture.
    unsafe { GetWindowThreadProcessId(handle, &mut pid) };
    pid
}
