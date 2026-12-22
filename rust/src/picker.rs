use super::*;
use windows_sys::Win32::UI::HiDpi::{
    SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};

impl App {
    pub(super) unsafe fn pick(&mut self, main: HWND) {
        if self.worker.is_some() || self.settings || self.picking {
            return;
        }
        let class = wide("AutoClickerPro.PointPicker");
        let instance = GetModuleHandleW(null());
        let mut wc: WNDCLASSW = zeroed();
        wc.lpfnWndProc = Some(picker_proc);
        wc.hInstance = instance;
        wc.hCursor = LoadCursorW(null_mut(), IDC_CROSS);
        wc.hbrBackground = GetStockObject(BLACK_BRUSH);
        wc.lpszClassName = class.as_ptr();
        RegisterClassW(&wc);
        // Only the picker uses physical monitor geometry. Keep the main UI's scaling.
        let previous = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let overlay = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            class.as_ptr(),
            null(),
            WS_POPUP,
            GetSystemMetrics(SM_XVIRTUALSCREEN),
            GetSystemMetrics(SM_YVIRTUALSCREEN),
            GetSystemMetrics(SM_CXVIRTUALSCREEN),
            GetSystemMetrics(SM_CYVIRTUALSCREEN),
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if !previous.is_null() {
            SetThreadDpiAwarenessContext(previous);
        }
        // Never use WS_EX_TRANSPARENT: the target must not receive selection clicks.
        if overlay.is_null() || SetLayeredWindowAttributes(overlay, 0, 85, LWA_ALPHA) == 0 {
            if !overlay.is_null() {
                DestroyWindow(overlay);
            }
            set(
                main,
                13,
                self.tr("انتخاب روی صفحه ممکن نیست", "Could not open the picker"),
            );
            return;
        }
        self.picking = true;
        self.overlay = overlay as isize;
        self.pressed_point = None;
        SetWindowLongPtrW(overlay, GWLP_USERDATA, main as isize);
        ShowWindow(overlay, SW_SHOW);
        SetForegroundWindow(overlay);
        SetFocus(overlay);
        ShowWindow(main, SW_HIDE);
    }

    unsafe fn finish_pick(&mut self, main: HWND, point: Option<Point>) {
        let popup = self.overlay as HWND;
        self.overlay = 0;
        self.picking = false;
        self.pressed_point = None;
        if let Some((x, y)) = point {
            let old = if self.mode == 2 {
                get(main, 30)
            } else {
                String::new()
            };
            let mut list = old.trim_end().to_owned();
            if !list.is_empty() {
                list.push_str("\r\n");
            }
            list.push_str(&format!("{x}, {y}"));
            set(main, 30, &list);
            if self.mode == 0 {
                self.mode = 1;
            }
            set(
                main,
                13,
                &format!(
                    "{}   •   X = {x}     Y = {y}",
                    self.tr("ثبت شد", "Point saved")
                ),
            );
        } else {
            set(main, 13, "");
        }
        self.labels(main);
        ShowWindow(main, SW_SHOW);
        DestroyWindow(popup);
        SetForegroundWindow(main);
        let edit = GetDlgItem(main, 30);
        if point.is_some() {
            let end = GetWindowTextLengthW(edit);
            SendMessageW(edit, 0x00B1, end as usize, end as isize); // EM_SETSEL
            SendMessageW(edit, 0x00B7, 0, 0); // EM_SCROLLCARET
        }
        SetFocus(GetDlgItem(main, 45));
    }
}

unsafe extern "system" fn picker_proc(w: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let main = GetWindowLongPtrW(w, GWLP_USERDATA) as HWND;
    if main.is_null() {
        return DefWindowProcW(w, msg, wp, lp);
    }
    if msg == WM_ACTIVATE && wp & 0xffff == 0 {
        PostMessageW(w, WM_CLOSE, 0, 0);
        return 0;
    }
    if msg == WM_PAINT {
        let mut ps = zeroed();
        let dc = BeginPaint(w, &mut ps);
        let mut r: RECT = zeroed();
        GetClientRect(w, &mut r);
        FillRect(dc, &r, GetStockObject(BLACK_BRUSH));
        APP.with(|cell| {
            if let Ok(a) = cell.try_borrow() {
                let s = wide(a.tr(
                    "کلیک چپ یا Space برای ثبت نقطه    •    راست‌کلیک یا Esc برای لغو",
                    "Click or press Space to pick   •   Right-click or Esc to cancel",
                ));
                let old = SelectObject(dc, a.heading as _);
                SetTextColor(dc, 0xffffff);
                SetBkMode(dc, TRANSPARENT as i32);
                r.left = -GetSystemMetrics(SM_XVIRTUALSCREEN);
                r.top = 30 - GetSystemMetrics(SM_YVIRTUALSCREEN);
                r.right = r.left + GetSystemMetrics(SM_CXSCREEN);
                r.bottom = r.top + 60;
                DrawTextW(
                    dc,
                    s.as_ptr(),
                    -1,
                    &mut r,
                    DT_SINGLELINE | DT_VCENTER | DT_CENTER,
                );
                SelectObject(dc, old);
            }
        });
        EndPaint(w, &ps);
        return 0;
    }
    let handled = APP.with(|cell| {
        let Ok(mut a) = cell.try_borrow_mut() else {
            return false;
        };
        if a.overlay != w as isize {
            return false;
        }
        match msg {
            WM_LBUTTONDOWN => {
                // Use the actual press position, even if the pointer moves before release.
                let mut pt = POINT {
                    x: lp as i16 as i32,
                    y: (lp >> 16) as i16 as i32,
                };
                if ClientToScreen(w, &mut pt) != 0 {
                    a.pressed_point = Some((pt.x, pt.y));
                }
            }
            WM_LBUTTONUP => {
                if let Some(pt) = a.pressed_point.take() {
                    a.finish_pick(main, Some(pt));
                }
            }
            WM_KEYDOWN if wp == VK_SPACE as usize && lp & (1 << 30) == 0 => {
                let mut pt = zeroed();
                if GetPhysicalCursorPos(&mut pt) != 0 {
                    a.finish_pick(main, Some((pt.x, pt.y)));
                }
            }
            WM_KEYDOWN if wp == VK_ESCAPE as usize => a.finish_pick(main, None),
            WM_RBUTTONUP | WM_CLOSE => a.finish_pick(main, None),
            _ => return false,
        }
        true
    });
    if handled {
        0
    } else {
        DefWindowProcW(w, msg, wp, lp)
    }
}
