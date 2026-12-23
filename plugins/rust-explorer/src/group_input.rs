//! Native modal editor for a group name or link alias. The dialog manager handles
//! focus, tab order, Enter and Escape, leaving IME composition to the edit control.
use super::*;
use std::cell::Cell;
use windows_sys::Win32::Graphics::Gdi::{DC_BRUSH, HDC, SetBkColor, SetDCBrushColor, SetTextColor};

const INPUT: i32 = 101;

// Standard in-memory Win32 dialog resource. Each item starts on a DWORD boundary.
// Dimensions are dialog units so the controls scale together with the dialog font.
#[repr(C, align(4))]
struct Item {
    header: DLGITEMTEMPLATE,
    class: [u16; 2],
    title: u16,
    extra_bytes: u16,
}

#[repr(C, align(4))]
struct Dialog {
    header: DLGTEMPLATE,
    menu_class_title: [u16; 3],
    points: u16,
    face: [u16; 9],
    items: [Item; 3],
}

fn template() -> Dialog {
    let item = |id: i32, class, style, x, y, cx| Item {
        header: DLGITEMTEMPLATE { style: WS_CHILD | WS_VISIBLE | WS_TABSTOP | style, dwExtendedStyle: 0, x, y, cx, cy: 16, id: id as u16 },
        class: [0xffff, class], title: 0, extra_bytes: 0,
    };
    let style = WS_POPUP | WS_CAPTION | WS_SYSMENU | (DS_MODALFRAME | DS_CENTER | DS_SETFONT) as u32;
    Dialog {
        header: DLGTEMPLATE { style, dwExtendedStyle: 0, cdit: 3, x: 0, y: 0, cx: 232, cy: 62 },
        menu_class_title: [0; 3], points: 9, face: (*b"Segoe UI\0").map(u16::from),
        items: [
            item(INPUT, 0x81, WS_BORDER | ES_AUTOHSCROLL as u32, 10, 10, 212),
            item(IDOK, 0x80, BS_DEFPUSHBUTTON as u32, 104, 36, 56),
            item(IDCANCEL, 0x80, BS_PUSHBUTTON as u32, 166, 36, 56),
        ],
    }
}

struct Prompt<'a> {
    title: &'a str,
    initial: &'a str,
    result: Cell<Option<String>>,
}

unsafe extern "system" fn dialog_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> isize {
    unsafe {
        match msg {
            WM_INITDIALOG => {
                if GetWindowLongPtrW(h, GWLP_USERDATA) != 0 || lp == 0 { return 0; }
                SetWindowLongPtrW(h, GWLP_USERDATA, lp);
                let input = &*(lp as *const Prompt);
                ui::dark_title(h);
                SetWindowTextW(h, w(input.title).as_ptr());
                let ok = t!("ОК", "OK", ja: "OK", pt: "OK", zh: "确定", cs: "OK", es: "Aceptar", de: "OK", fr: "OK", tr: "Tamam", tw: "確定", ko: "확인");
                let cancel = t!("Отмена", "Cancel", ja: "キャンセル", pt: "Cancelar", zh: "取消", cs: "Zrušit", es: "Cancelar", de: "Abbrechen", fr: "Annuler", tr: "İptal", tw: "取消", ko: "취소");
                for (id, text) in [(IDOK, ok), (IDCANCEL, cancel)] {
                    let button = GetDlgItem(h, id);
                    SetWindowTextW(button, w(text).as_ptr());
                    if !winrust_common::style::style().light() {
                        SetWindowTheme(button, w("DarkMode_Explorer").as_ptr(), ptr::null());
                    }
                }
                let edit = GetDlgItem(h, INPUT);
                let margin = ui::sc(5) as isize;
                SendMessageW(edit, EM_SETMARGINS, (EC_LEFTMARGIN | EC_RIGHTMARGIN) as usize, margin | (margin << 16));
                SetWindowTextW(edit, w(input.initial).as_ptr());
                SendMessageW(edit, EM_SETSEL, 0, -1);
                1 // focus the first tab stop
            }
            WM_CTLCOLORDLG | WM_CTLCOLOREDIT => {
                let bg = if msg == WM_CTLCOLORDLG { ui::pal().bg } else { ui::pill() };
                SetBkColor(wp as HDC, bg);
                SetTextColor(wp as HDC, ui::pal().text);
                SetDCBrushColor(wp as HDC, bg);
                GetStockObject(DC_BRUSH) as isize
            }
            WM_COMMAND if wp == IDOK as usize => {
                let Some(input) = (GetWindowLongPtrW(h, GWLP_USERDATA) as *const Prompt).as_ref() else { return 0 };
                let edit = GetDlgItem(h, INPUT);
                let len = GetWindowTextLengthW(edit).max(0);
                let mut text = vec![0u16; len as usize + 1];
                let n = GetWindowTextW(edit, text.as_mut_ptr(), text.len() as i32).max(0) as usize;
                input.result.set(Some(String::from_utf16_lossy(&text[..n])));
                EndDialog(h, IDOK as isize);
                1
            }
            WM_COMMAND if wp == IDCANCEL as usize => { EndDialog(h, IDCANCEL as isize); 1 }
            WM_CLOSE => { EndDialog(h, IDCANCEL as isize); 1 }
            _ => 0,
        }
    }
}

/// An empty string is valid when clearing an alias. Only cancellation or failure returns None.
pub(super) fn prompt(owner: HWND, title: &str, initial: &str) -> Option<String> {
    let dialog = template();
    let input = Prompt { title, initial, result: Cell::new(None) };
    // DialogBox is synchronous. Both the template and the Prompt outlive all callbacks.
    let id = unsafe {
        DialogBoxIndirectParamW(GetModuleHandleW(ptr::null()), (&raw const dialog).cast(), owner,
            Some(dialog_proc), &input as *const Prompt as isize)
    };
    if id == IDOK as isize { input.result.take() } else { None }
}
