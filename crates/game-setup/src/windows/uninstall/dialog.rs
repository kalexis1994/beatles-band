//! Windows Settings can start removal with basic MSI UI, skipping every
//! authored WiX dialog. Use the same native dialog in both interactive modes.
use crate::user_cleanup::{CATEGORIES, Selection};
use std::ptr;
use windows_sys::Win32::{Foundation::HWND, UI::WindowsAndMessaging::*};

const FIRST_CHECK: u16 = 100;
const BUTTON: u16 = 0x80;
const STATIC: u16 = 0x82;

fn text(words: &mut Vec<u16>, value: &str) {
    words.extend(value.encode_utf16().chain([0]));
}

fn align(words: &mut Vec<u16>) {
    if !words.len().is_multiple_of(2) {
        words.push(0);
    }
}

fn control(words: &mut Vec<u16>, class: u16, style: u32, id: u16, bounds: [u16; 4], label: &str) {
    align(words);
    let style = WS_CHILD | WS_VISIBLE | style;
    words.extend([style as u16, (style >> 16) as u16, 0, 0]);
    words.extend(bounds);
    words.extend([id, 0xffff, class]);
    text(words, label);
    words.push(0);
}

/// Standard DLGTEMPLATE with DWORD-aligned controls and UTF-16 captions.
fn template(intro: &str, labels: &[String], keep: &str, review: &str) -> Vec<u32> {
    let style = WS_POPUP
        | WS_CAPTION
        | WS_SYSMENU
        | (DS_CENTER | DS_SETFONT | DS_SETFOREGROUND | DS_MODALFRAME) as u32;
    let mut words = vec![
        style as u16,
        (style >> 16) as u16,
        WS_EX_APPWINDOW as u16,
        (WS_EX_APPWINDOW >> 16) as u16,
        labels.len() as u16 + 3,
        0,
        0,
        290,
        187,
        0,
        0,
    ];
    text(&mut words, "The Beatle Band");
    words.push(10);
    text(&mut words, "Segoe UI");
    control(&mut words, STATIC, 0, 99, [14, 12, 262, 36], intro);
    for (index, label) in labels.iter().enumerate() {
        let row = index as u16;
        control(
            &mut words,
            BUTTON,
            WS_TABSTOP | BS_AUTOCHECKBOX as u32,
            FIRST_CHECK + row,
            [16, 50 + 19 * row, 260, 16],
            label,
        );
    }
    control(
        &mut words,
        BUTTON,
        WS_TABSTOP | BS_DEFPUSHBUTTON as u32,
        IDCANCEL as u16,
        [56, 155, 106, 20],
        keep,
    );
    control(
        &mut words,
        BUTTON,
        WS_TABSTOP,
        IDOK as u16,
        [170, 155, 106, 20],
        review,
    );
    align(&mut words);
    words
        .chunks_exact(2)
        .map(|pair| u32::from(pair[0]) | (u32::from(pair[1]) << 16))
        .collect()
}

unsafe fn checked(window: HWND) -> u32 {
    let mut mask = 0;
    for index in 0..CATEGORIES.len() {
        // SAFETY: the dialog owns all checkbox windows during WM_COMMAND.
        let button = unsafe { GetDlgItem(window, i32::from(FIRST_CHECK) + index as i32) };
        if !button.is_null() && unsafe { SendMessageW(button, BM_GETCHECK, 0, 0) } == 1 {
            mask |= 1 << index;
        }
    }
    mask
}

unsafe extern "system" fn respond(window: HWND, message: u32, wparam: usize, _: isize) -> isize {
    let id = (wparam & 0xffff) as i32;
    let bits = match message {
        WM_INITDIALOG => return 1,
        WM_CLOSE => 0,
        WM_COMMAND if id == IDCANCEL => 0,
        // SAFETY: this callback runs synchronously on the dialog thread.
        WM_COMMAND if id == IDOK => unsafe { checked(window) },
        _ => return 0,
    };
    // SAFETY: only the active modal window is ended, returning a value, never a pointer.
    unsafe { EndDialog(window, bits as isize) };
    1
}

pub(super) fn select(
    intro: &str,
    labels: &[String],
    keep: &str,
    review: &str,
) -> Option<Selection> {
    if labels.len() != CATEGORIES.len()
        || labels.iter().any(String::is_empty)
        || [intro, keep, review].contains(&"")
    {
        return None;
    }
    let layout = template(intro, labels, keep, review);
    // SAFETY: the aligned allocation lives throughout the modal call. All
    // controls use system classes. No handles or pointers escape the dialog.
    let result = unsafe {
        DialogBoxIndirectParamW(
            ptr::null_mut(),
            layout.as_ptr().cast(),
            ptr::null_mut(),
            Some(respond),
            0,
        )
    };
    Selection::from_bits(u32::try_from(result).ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hidden_system_dialog_starts_unchecked_and_returns_only_selected_bits() {
        let labels = CATEGORIES.map(|(key, _)| key.to_owned());
        let layout = template("Choose", &labels, "Keep all", "Review");
        // SAFETY: create a hidden modeless copy and destroy it on this thread.
        unsafe {
            let window = CreateDialogIndirectParamW(
                ptr::null_mut(),
                layout.as_ptr().cast(),
                ptr::null_mut(),
                Some(respond),
                0,
            );
            assert!(!window.is_null());
            assert_eq!(IsWindowVisible(window), 0);
            assert_eq!(checked(window), 0);
            for index in [0, 3] {
                SendMessageW(
                    GetDlgItem(window, i32::from(FIRST_CHECK) + index),
                    BM_SETCHECK,
                    1,
                    0,
                );
            }
            let bits = checked(window);
            DestroyWindow(window);
            assert_eq!(bits, 9);
        }
    }
}
