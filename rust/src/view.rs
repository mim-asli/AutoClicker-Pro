use super::*;
use windows_sys::Win32::UI::Controls::DRAWITEMSTRUCT;

const W: i32 = 792;
const H: i32 = 626;
const BUTTONS: &[(i32, i32, i32, i32, i32)] = &[
    (40, 558, 21, 84, 34),
    (41, 650, 21, 76, 34),
    (57, 734, 21, 36, 34),
    (42, 605, 151, 145, 37),
    (43, 432, 151, 159, 37),
    (47, 432, 280, 318, 34),
    (60, 40, 126, 107, 35),
    (61, 149, 126, 107, 35),
    (62, 258, 126, 107, 35),
    (45, 40, 279, 214, 36),
    (48, 264, 279, 101, 36),
    (46, 571, 363, 179, 39),
    (51, 40, 410, 141, 36),
    (52, 191, 410, 92, 36),
    (49, 603, 481, 167, 38),
    (50, 427, 481, 164, 38),
    (53, 214, 481, 201, 38),
    (54, 22, 481, 180, 38),
    (55, 553, 550, 217, 52),
    (56, 390, 550, 151, 52),
];

fn rgb(c: u32) -> u32 {
    (c & 0xff00) | ((c & 255) << 16) | (c >> 16)
}
struct Palette {
    bg: u32,
    card: u32,
    field: u32,
    border: u32,
    text: u32,
    soft: u32,
    accent: u32,
    ink: u32,
    active: u32,
}
fn rect(x: i32, y: i32, w: i32, h: i32) -> RECT {
    RECT {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    }
}

struct Canvas(HDC);
impl Canvas {
    unsafe fn panel(&self, x: i32, y: i32, w: i32, h: i32, r: i32, color: u32, border: u32) {
        let brush = CreateSolidBrush(rgb(color));
        let pen = CreatePen(PS_SOLID, 1, rgb(border));
        let old_brush = SelectObject(self.0, brush);
        let old_pen = SelectObject(self.0, pen);
        RoundRect(self.0, x, y, x + w, y + h, r * 2, r * 2);
        SelectObject(self.0, old_pen);
        SelectObject(self.0, old_brush);
        DeleteObject(pen);
        DeleteObject(brush);
    }
    unsafe fn fill(&self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        let b = CreateSolidBrush(rgb(c));
        FillRect(self.0, &rect(x, y, w, h), b);
        DeleteObject(b);
    }
    unsafe fn line(&self, points: &[(i32, i32)], size: i32, color: u32) {
        let pen = CreatePen(PS_SOLID, size, rgb(color));
        let prev = SelectObject(self.0, pen);
        let pts: Vec<POINT> = points.iter().map(|&(x, y)| POINT { x, y }).collect();
        Polyline(self.0, pts.as_ptr(), pts.len() as i32);
        SelectObject(self.0, prev);
        DeleteObject(pen);
    }
    unsafe fn label(
        &self,
        s: &str,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        font: isize,
        c: u32,
        align: u32,
    ) {
        let prev = SelectObject(self.0, font as _);
        SetTextColor(self.0, rgb(c));
        SetBkMode(self.0, TRANSPARENT as i32);
        DrawTextW(
            self.0,
            wide(s).as_ptr(),
            -1,
            &mut rect(x, y, w, h),
            DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS | align,
        );
        SelectObject(self.0, prev);
    }
}

impl App {
    fn colors(&self) -> Palette {
        if self.light {
            Palette {
                bg: 0xeff3f8,
                card: 0xffffff,
                field: 0xf4f7fb,
                border: 0xd4dfea,
                text: 0x162433,
                soft: 0x50627a,
                accent: [0x007663, 0x1559bc, 0x7439b6][self.accent],
                ink: 0xffffff,
                active: [0xe2f6ee, 0xe4efff, 0xf1e6ff][self.accent],
            }
        } else {
            Palette {
                bg: 0x0d121c,
                card: 0x171f2e,
                field: 0x0f1623,
                border: 0x303d52,
                text: 0xf0f5ff,
                soft: 0xa6b5cc,
                accent: [0x56e3bd, 0x78b7ff, 0xc2a0ff][self.accent],
                ink: 0x101823,
                active: [0x193b39, 0x1d3555, 0x392c50][self.accent],
            }
        }
    }
    pub(super) unsafe fn theme(&mut self, w: HWND) {
        if self.bg != 0 {
            DeleteObject(self.bg as _);
        }
        self.bg = CreateSolidBrush(rgb(self.colors().field)) as isize;
        #[link(name = "dwmapi")]
        extern "system" {
            fn DwmSetWindowAttribute(w: HWND, k: u32, v: *const i32, n: u32) -> i32;
        }
        DwmSetWindowAttribute(w, 20, &(!self.light as i32), 4);
        InvalidateRect(w, null(), 0);
    }
    pub(super) unsafe fn init(&mut self, w: HWND) {
        self.sound = true;
        self.font = font(16, 400);
        self.heading = font(20, 650);
        self.strong = font(16, 600);
        self.small = font(14, 400);
        self.mono = CreateFontW(
            -18,
            0,
            0,
            0,
            500,
            0,
            0,
            0,
            1,
            0,
            0,
            5,
            0,
            wide("Consolas").as_ptr(),
        ) as isize;
        self.theme(w);
        for id in [11, 12, 13] {
            control(w, id, "STATIC", 0, 0, 0, 0, self.font);
        }
        for (id, x, y, b, h) in [
            (20, 613, 235, 129, 23),
            (21, 440, 235, 143, 23),
            (22, 578, 418, 165, 23),
            (23, 365, 418, 139, 23),
            (30, 52, 182, 300, 76),
        ] {
            control(w, id, "EDIT", x, y, b, h, self.mono);
        }
        for &(id, x, y, b, h) in BUTTONS {
            control(w, id, "BUTTON", x, y, b, h, self.font);
        }
        set(w, 20, "100");
        set(w, 21, "0");
        set(w, 22, &clock(local_us() + 60_000_000));
        set(w, 23, "0");
        set(w, 11, "ntp.time.ir");
        self.key = 5;
        self.register(w);
        self.labels(w);
        SetTimer(w, 1, 50, None);
    }
    pub(super) unsafe fn labels(&self, w: HWND) {
        let t = |a, b| self.tr(a, b);
        for (id, s) in [
            (40, t("English", "فارسی")),
            (
                41,
                if self.light {
                    t("تیره", "Dark")
                } else {
                    t("روشن", "Light")
                },
            ),
            (
                42,
                [t("چپ", "Left"), t("راست", "Right"), t("وسط", "Middle")][self.button],
            ),
            (
                43,
                if self.double {
                    t("دوبار", "Double")
                } else {
                    t("یک بار", "Single")
                },
            ),
            (
                45,
                if self.picking {
                    t("لغو انتخاب", "Cancel")
                } else if self.mode == 2 {
                    t("افزودن نقطه", "Add point")
                } else {
                    t("انتخاب نقطه", "Pick point")
                },
            ),
            (46, t("زمان‌بندی شروع", "Schedule start")),
            (
                47,
                t("فاصلهٔ تصادفی  (±۱۰ میلی‌ثانیه)", "Random interval  (±10 ms)"),
            ),
            (48, t("پاک کردن", "Clear")),
            (49, t("صدای اعلان", "Sound")),
            (50, t("ثبت CSV", "CSV log")),
            (51, t("بررسی زمان", "Check NTP")),
            (52, t("بازنشانی", "Reset")),
            (53, t("همیشه روی صفحه", "Always on top")),
            (
                55,
                if self.worker.is_some() {
                    t("توقف", "Stop")
                } else {
                    t("شروع", "Start")
                },
            ),
            (56, t("تست بدون کلیک", "Timing test")),
            (57, t("رنگ", "Accent")),
            (60, t("چند نقطه", "Sequence")),
            (61, t("نقطهٔ ثابت", "Fixed")),
            (62, t("مکان فعلی", "Cursor")),
        ] {
            set(w, id, s);
        }
        set(
            w,
            54,
            &format!(
                "{}    {}{}",
                t("میانبر", "Hotkey"),
                KEYS[self.key].0,
                if self.registered { "" } else { " !" }
            ),
        );
        ShowWindow(
            GetDlgItem(w, 30),
            if self.mode == 0 { SW_HIDE } else { SW_SHOWNA },
        );
        for id in [
            20, 21, 22, 23, 30, 42, 43, 45, 46, 47, 48, 50, 51, 52, 54, 56, 60, 61, 62,
        ] {
            let enabled = self.worker.is_none()
                && (!self.picking || id == 45)
                && !(self.ntp.is_some() && matches!(id, 51 | 52 | 56))
                && !(id == 48 && self.mode == 0)
                && !(id == 21 && self.mode == 2);
            EnableWindow(GetDlgItem(w, id), enabled as i32);
        }
        EnableWindow(
            GetDlgItem(w, 55),
            (!self.picking && self.ntp.is_none()) as i32,
        );
        for id in [20, 21, 22, 23, 30]
            .into_iter()
            .chain(BUTTONS.iter().map(|v| v.0))
        {
            InvalidateRect(GetDlgItem(w, id), null(), 1);
        }
        InvalidateRect(w, null(), 0);
    }
    pub(super) unsafe fn edit_color(&self, dc: HDC, ctrl: HWND) -> isize {
        let p = self.colors();
        SetBkColor(dc, rgb(p.field));
        SetTextColor(
            dc,
            rgb(if IsWindowEnabled(ctrl) != 0 {
                p.text
            } else {
                p.soft
            }),
        );
        self.bg
    }
    pub(super) unsafe fn button_paint(&self, w: HWND, lp: LPARAM) {
        let item = &*(lp as *const DRAWITEMSTRUCT);
        let id = item.CtlID as i32;
        let b = item.rcItem.right;
        let h = item.rcItem.bottom;
        let dc = Canvas(item.hDC);
        let p = self.colors();
        let s = get(w, id);
        let disabled = item.itemState & 4 != 0;
        let focus = item.itemState & 16 != 0;
        let pressed = item.itemState & 1 != 0;
        let toggle = match id {
            46 => Some(self.scheduled),
            47 => Some(self.jitter),
            49 => Some(self.sound),
            50 => Some(self.log),
            53 => Some(self.top),
            _ => None,
        };
        let selected = matches!(id, 60..=62) && id == 62 - self.mode as i32;
        let primary = id == 55;
        let surface = if matches!(id,42..=48|51|52|60..=62) {
            p.card
        } else {
            p.bg
        };
        let mut bg = if selected || id == 45 || pressed {
            p.active
        } else if toggle.is_some() {
            surface
        } else {
            p.field
        };
        let mut fg = if selected || id == 45 {
            p.accent
        } else {
            p.text
        };
        if primary {
            bg = if self.worker.is_some() {
                0xf37680
            } else {
                p.accent
            };
            fg = if self.worker.is_some() {
                0x261119
            } else {
                p.ink
            };
        }
        if disabled {
            bg = surface;
            fg = p.soft;
        }
        let border = if focus || selected {
            p.accent
        } else if primary || toggle.is_some() {
            bg
        } else {
            p.border
        };
        dc.fill(0, 0, b, h, surface);
        dc.panel(0, 0, b, h, if primary { 12 } else { 9 }, bg, border);
        let y = h / 2;
        if let Some(on) = toggle {
            let x = if self.en { b - 45 } else { 8 };
            dc.panel(
                x,
                y - 9,
                36,
                18,
                9,
                if on { p.accent } else { p.border },
                if on { p.accent } else { p.border },
            );
            let knob = if on { p.ink } else { p.text };
            dc.panel(x + if on { 20 } else { 3 }, y - 6, 12, 12, 6, knob, knob);
            dc.label(
                &s,
                if self.en { 10 } else { 51 },
                0,
                b - 62,
                h,
                self.font,
                fg,
                if self.en {
                    DT_LEFT
                } else {
                    DT_RIGHT | DT_RTLREADING
                },
            );
        } else if id == 57 {
            dc.panel(b / 2 - 8, y - 8, 16, 16, 8, p.accent, p.accent);
        } else if primary {
            let x = b / 2 - 43;
            if self.worker.is_some() {
                dc.panel(x, y - 7, 14, 14, 3, fg, fg);
            } else {
                for i in 0..13 {
                    let d = 7 - i / 2;
                    dc.fill(x + i, y - d, 1, 2 * d + 1, fg);
                }
            }
            dc.label(&s, 20, 0, b - 20, h, self.heading, fg, DT_CENTER);
        } else {
            if matches!(id, 42 | 43 | 54) {
                let x = if self.en { b - 19 } else { 15 };
                dc.line(&[(x - 4, y - 2), (x, y + 2), (x + 4, y - 2)], 2, p.soft);
            }
            dc.label(&s, 0, 0, b, h, self.strong, fg, DT_CENTER);
        }
    }
    pub(super) unsafe fn paint(&self, w: HWND, print: HDC) {
        let mut ps = zeroed();
        let target = if print.is_null() {
            BeginPaint(w, &mut ps)
        } else {
            print
        };
        let mem = CreateCompatibleDC(target);
        let bmp = CreateCompatibleBitmap(target, W, H);
        let old = SelectObject(mem, bmp);
        if print.is_null() {
            let region = CreateRectRgn(0, 0, 0, 0);
            if GetClipRgn(target, region) == 1 {
                SelectClipRgn(mem, region);
            }
            DeleteObject(region);
        }
        let d = Canvas(mem);
        let p = self.colors();
        let t = |a, b| self.tr(a, b);
        let align = if self.en {
            DT_LEFT
        } else {
            DT_RIGHT | DT_RTLREADING
        };
        d.fill(0, 0, W, H, p.bg);
        d.panel(22, 17, 43, 43, 13, p.accent, p.accent);
        d.line(
            &[
                (35, 28),
                (38, 48),
                (42, 42),
                (49, 49),
                (53, 45),
                (46, 38),
                (53, 35),
                (35, 28),
            ],
            2,
            p.ink,
        );
        d.label(
            "AutoClicker Pro",
            77,
            15,
            200,
            28,
            self.heading,
            p.text,
            DT_LEFT,
        );
        d.label(
            "WINDOWS    /    2.0.1",
            78,
            40,
            200,
            21,
            self.small,
            p.soft,
            DT_LEFT,
        );
        d.label(
            &clock(local_us() + self.correction),
            276,
            18,
            248,
            39,
            self.mono,
            p.accent,
            DT_CENTER,
        );
        for (x, y, b, h) in [(22, 77, 362, 256), (410, 77, 360, 256), (22, 347, 748, 118)] {
            d.panel(x, y, b, h, 16, p.card, p.border);
        }
        for (x, title) in [
            (40, t("موقعیت کلیک", "Click location")),
            (432, t("تنظیمات کلیک", "Click settings")),
        ] {
            d.label(
                title,
                x,
                86,
                if x == 40 { 325 } else { 318 },
                32,
                self.heading,
                p.text,
                align,
            );
        }
        for (x, y, b, s) in [
            (605, 120, 145, t("دکمهٔ ماوس", "Mouse button")),
            (432, 120, 159, t("نوع کلیک", "Click type")),
            (605, 197, 145, t("فاصله (میلی‌ثانیه)", "Interval (ms)")),
            (432, 197, 159, t("مدت (ثانیه)", "Duration (s)")),
            (356, 371, 157, t("آفست (میلی‌ثانیه)", "Offset (ms)")),
        ] {
            d.label(s, x, y, b, 27, self.font, p.soft, align);
        }
        for (x, y, b) in [
            (605, 227, 145),
            (432, 227, 159),
            (571, 410, 179),
            (356, 410, 157),
        ] {
            d.panel(x, y, b, 37, 9, p.field, p.border);
        }
        if self.mode == 0 {
            let mut pt = zeroed();
            GetPhysicalCursorPos(&mut pt);
            d.panel(40, 173, 325, 94, 10, p.field, p.border);
            d.panel(180, 184, 44, 44, 22, p.active, p.active);
            d.panel(190, 194, 24, 24, 12, p.active, p.accent);
            d.line(&[(202, 190), (202, 198)], 2, p.accent);
            d.line(&[(202, 214), (202, 222)], 2, p.accent);
            d.line(&[(186, 206), (194, 206)], 2, p.accent);
            d.line(&[(210, 206), (218, 206)], 2, p.accent);
            d.panel(199, 203, 6, 6, 3, p.accent, p.accent);
            d.label(
                &format!("X  {}     Y  {}", pt.x, pt.y),
                40,
                230,
                325,
                29,
                self.mono,
                p.soft,
                DT_CENTER,
            );
        } else {
            d.panel(40, 173, 325, 94, 10, p.field, p.border);
        }
        d.fill(318, 366, 1, 80, p.border);
        d.label(&get(w, 11), 40, 365, 262, 34, self.font, p.soft, DT_CENTER);
        d.fill(22, 532, 748, 1, p.border);
        d.panel(23, 553, 9, 9, 5, p.accent, p.accent);
        let status = get(w, 12);
        if status.starts_with("T −") {
            d.label(&status, 42, 543, 337, 29, self.mono, p.text, DT_LEFT);
        } else {
            let total = self.total
                + if self.worker.is_some() && !self.dry {
                    self.progress.count.load(Relaxed)
                } else {
                    0
                };
            let clicks = format!("{} {}", total, t("کلیک", "clicks"));
            let late = format!("{} µs", self.progress.late.load(Relaxed));
            d.label(&status, 42, 543, 90, 29, self.strong, p.text, DT_LEFT);
            d.label(&clicks, 134, 543, 110, 29, self.font, p.text, DT_CENTER);
            d.label(
                t("تأخیر", "Late"),
                250,
                543,
                44,
                29,
                self.font,
                p.soft,
                DT_LEFT,
            );
            d.label(&late, 296, 543, 88, 29, self.font, p.text, DT_LEFT);
        }
        let msg = get(w, 13);
        let help = if !msg.is_empty() {
            &msg
        } else if self.mode == 2 {
            t("هر خط یک نقطه با قالب X, Y", "One X, Y pair per line")
        } else {
            t(
                "مدت صفر یعنی اجرای نامحدود",
                "Set duration to 0 for unlimited clicks",
            )
        };
        d.label(
            help,
            22,
            574,
            358,
            38,
            self.small,
            if msg.is_empty() { p.soft } else { p.accent },
            DT_LEFT,
        );
        BitBlt(target, 0, 0, W, H, mem, 0, 0, SRCCOPY);
        SelectObject(mem, old);
        DeleteObject(bmp);
        DeleteDC(mem);
        if print.is_null() {
            EndPaint(w, &ps);
        }
    }
}
