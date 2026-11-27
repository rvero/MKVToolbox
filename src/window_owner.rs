use windows_sys::Win32::{Foundation::{BOOL, HWND, LPARAM}, UI::WindowsAndMessaging::{EnumWindows, GetWindow, GetWindowTextW, GetWindowThreadProcessId, SetWindowLongPtrW, GWLP_HWNDPARENT, GW_OWNER}};

struct Search<'a> { title: &'a str, process: u32, found: HWND }
unsafe extern "system" fn find_window(hwnd: HWND, param: LPARAM) -> BOOL {
    let search = &mut *(param as *mut Search<'_>);
    let mut process = 0;
    GetWindowThreadProcessId(hwnd, &mut process);
    if process != search.process { return 1; }
    let mut title = [0u16; 256];
    let len = GetWindowTextW(hwnd, title.as_mut_ptr(), title.len() as i32);
    if len > 0 && String::from_utf16_lossy(&title[..len as usize]) == search.title {
        search.found = hwnd;
        return 0;
    }
    1
}

/// Associate the native dialog with its owner before disabling that owner.
pub fn attach_dialog(title: &str, owner: HWND) -> bool {
    if owner.is_null() { return false; }
    let mut search = Search { title, process: std::process::id(), found: std::ptr::null_mut() };
    unsafe {
        EnumWindows(Some(find_window), (&mut search as *mut Search<'_>) as LPARAM);
        if search.found.is_null() || search.found == owner { return false; }
        if GetWindow(search.found, GW_OWNER) != owner {
            SetWindowLongPtrW(search.found, GWLP_HWNDPARENT, owner as isize);
        }
        GetWindow(search.found, GW_OWNER) == owner
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow};
    #[test]
    fn associates_dialog_with_owner_and_refuses_missing_window() {
        unsafe {
            let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
            let root_title: Vec<u16> = "mkvtoolbox-test-owner\0".encode_utf16().collect();
            let dialog_title = format!("mkvtoolbox-test-dialog-{}", std::process::id());
            let dialog_wide: Vec<u16> = format!("{dialog_title}\0").encode_utf16().collect();
            let owner = CreateWindowExW(0, class.as_ptr(), root_title.as_ptr(), 0, 0, 0, 100, 100, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null());
            let dialog = CreateWindowExW(0, class.as_ptr(), dialog_wide.as_ptr(), 0, 0, 0, 100, 100, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null());
            assert!(!owner.is_null() && !dialog.is_null());
            assert!(!attach_dialog("mkvtoolbox-dialog-missing", owner));
            assert!(attach_dialog(&dialog_title, owner));
            assert_eq!(GetWindow(dialog, GW_OWNER), owner);
            DestroyWindow(dialog); DestroyWindow(owner);
        }
    }
}
