//! Windows shell integration. No PowerShell or external scripting runtime.
use crate::core::{Profile, Response, valid_id};
use std::path::PathBuf;
use windows::{
    Win32::{
        System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
            CoTaskMemFree, CoUninitialize, IPersistFile,
        },
        UI::Shell::{
            FOLDERID_Desktop, IShellLinkW, KF_FLAG_DEFAULT, SHGetKnownFolderPath, ShellLink,
        },
    },
    core::{HSTRING, Interface},
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM},
    UI::WindowsAndMessaging::{
        EnumWindows, GetWindowTextW, IsIconic, SW_RESTORE, SetForegroundWindow, ShowWindow,
    },
};

fn create_link(exe: &std::path::Path, args: &str, label: &str) -> windows::core::Result<()> {
    // All COM objects are created and released on the same worker thread.
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&HSTRING::from(exe.as_os_str()))?;
        link.SetArguments(&HSTRING::from(args))?;
        if let Some(parent) = exe.parent() {
            link.SetWorkingDirectory(&HSTRING::from(parent.as_os_str()))?;
        }
        link.SetIconLocation(&HSTRING::from(exe.as_os_str()), 0)?;
        let desktop = SHGetKnownFolderPath(&FOLDERID_Desktop, KF_FLAG_DEFAULT, None)?;
        let directory = desktop.to_string();
        CoTaskMemFree(Some(desktop.0.cast()));
        let target = PathBuf::from(directory?).join(label);
        let file: IPersistFile = link.cast()?;
        file.Save(&HSTRING::from(target.as_os_str()), true)
    }
}

pub(crate) fn shortcut(profile: &Profile) -> Response<()> {
    if !valid_id(&profile.id) {
        return Err("invalid_profile".into());
    }
    let executable = std::env::current_exe().map_err(|_| "shortcut_failed")?;
    let label = format!("Riot Profile {}.lnk", &profile.id[..12]);
    let args = format!("--profile {}", profile.id);
    // The link always points to the exact portable build the user selected.
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED)
            .ok()
            .map_err(|_| "shortcut_failed")?;
    }
    let result = create_link(&executable, &args, &label);
    unsafe {
        CoUninitialize();
    }
    result.map_err(|_| "shortcut_failed".into())
}

pub(crate) fn focus(profile: &Profile) {
    unsafe extern "system" fn visit(window: HWND, state: LPARAM) -> i32 {
        // EnumWindows calls synchronously, while the key lives on the stack.
        let key = unsafe { &*(state as *const String) };
        let mut title = [0u16; 512];
        let count = unsafe { GetWindowTextW(window, title.as_mut_ptr(), title.len() as i32) };
        if count > 0 && String::from_utf16_lossy(&title[..count as usize]).contains(key) {
            unsafe {
                if IsIconic(window) != 0 {
                    ShowWindow(window, SW_RESTORE);
                }
                SetForegroundWindow(window);
            }
            return 0;
        }
        1
    }
    let key = format!("rp_{}", profile.id);
    unsafe {
        EnumWindows(Some(visit), &key as *const String as LPARAM);
    }
}
