use super::*;
use windows_sys::Win32::UI::Controls::DRAWITEMSTRUCT;

const W: i32 = 792;
const H: i32 = 626;
const BUTTONS: &[(i32, i32, i32, i32, i32)] = &[
    (40, 668, 20, 102, 36),
    (70, 526, 76, 244, 44),
    (71, 274, 76, 244, 44),
    (72, 22, 76, 244, 44),
    (42, 605, 209, 145, 37),
    (43, 432, 209, 159, 37),
    (47, 432, 351, 318, 36),
    (61, 40, 190, 157, 37),
    (62, 206, 190, 159, 37),
    (45, 40, 351, 214, 36),
    (48, 264, 351, 101, 36),
    (46, 514, 447, 236, 40),
    (41, 432, 195, 151, 42),
    (57, 598, 195, 152, 42),
    (49, 432, 257, 318, 42),
    (53, 432, 320, 318, 42),
    (54, 40, 195, 325, 42),
    (50, 40, 245, 325, 42),
    (80, 262, 338, 103, 40),
    (81, 151, 338, 103, 40),
    (82, 40, 338, 103, 40),
    (51, 182, 444, 162, 42),
    (52, 40, 444, 132, 42),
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
            (20, 613, 294, 129, 23),
            (21, 440, 294, 143, 23),
            (22, 304, 462, 180, 23),
            (23, 48, 462, 166, 23),
            (30, 52, 251, 300, 76),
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
        self.other.inputs = ["100".into(), get(w, 22), "0".into(), String::new()];
        self.other.scheduled = true;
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
                    if self.scheduled {
                        t("زمان‌بندی", "Schedule")
                    } else {
                        t("شروع", "Start")
                    }
                },
            ),
            (56, t("تست بدون کلیک", "Timing test")),
            (57, t("رنگ اصلی", "Accent")),
            (80, t("کم‌مصرف", "Eco")),
            (81, t("متعادل", "Balanced")),
            (82, t("دقت بالا", "Ultra")),
            (70, t("کلیک خودکار", "Auto click")),
            (71, t("زمان‌بندی چندنقطه‌ای", "Point sequence")),
            (72, t("تنظیمات", "Settings")),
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
        for id in [20, 21, 22, 23, 30]
            .into_iter()
            .chain(BUTTONS.iter().map(|v| v.0))
        {
            let visible = match id {
                40 | 70..=72 => true,
                41 | 49..=54 | 57 | 80..=82 => self.settings,
                _ if self.settings => false,
                21 | 61 | 62 => self.mode != 2,
                22 | 23 => self.scheduled,
                30 | 48 => self.mode != 0,
                _ => true,
            };
            let h = GetDlgItem(w, id);
            ShowWindow(h, if visible { SW_SHOWNA } else { SW_HIDE });
            let enabled = match id {
                40 => true,
                55 => !self.picking && self.ntp.is_none(),
                51 | 52 | 56 if self.ntp.is_some() => false,
                _ => self.worker.is_none() && (!self.picking || id == 45),
            };
            EnableWindow(h, enabled as i32);
            if visible {
                InvalidateRect(h, null(), 1);
            }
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
        let page = if self.settings {
            72
        } else if self.mode == 2 {
            71
        } else {
            70
        };
        let selected =
            id == match self.timing {
                Timing::Eco => 80,
                Timing::Balanced => 81,
                Timing::Ultra => 82,
            } || id == page
                || (matches!(id, 61 | 62) && id == 62 - self.mode as i32);
        let primary = id == 55;
        let surface = if matches!(id, 41..=54 | 57 | 61 | 62 |80..=82) {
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
            dc.panel(13, y - 8, 16, 16, 8, p.accent, p.accent);
            dc.label(&s, 24, 0, b - 24, h, self.strong, fg, DT_CENTER);
        } else if primary {
            let x = b / 2
                - if self.scheduled && self.worker.is_none() {
                    63
                } else {
                    43
                };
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
            "WINDOWS    /    2.0.4",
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
        for (x, y, b, h) in [
            (22, 137, 362, 267),
            (410, 137, 360, 267),
            (22, 419, 748, 96),
        ] {
            d.panel(x, y, b, h, 16, p.card, p.border);
        }
        let title = |x, b, s: &str| d.label(s, x, 148, b, 32, self.heading, p.text, align);
        let caption = |x, y, b, s: &str| d.label(s, x, y, b, 26, self.font, p.soft, align);
        if self.settings {
            title(40, 325, t("کنترل و زمان‌بندی", "Controls and timing"));
            title(432, 318, t("ظاهر و اعلان‌ها", "Appearance and sound"));
            caption(40, 299, 325, t("حالت تایمر", "Timer mode"));
            d.label(
                t("هماهنگی ساعت برنامه", "App clock correction"),
                370,
                430,
                380,
                30,
                self.strong,
                p.text,
                align,
            );
            d.label(&get(w, 11), 370, 463, 380, 32, self.font, p.soft, align);
        } else {
            title(
                40,
                325,
                if self.mode == 2 {
                    t("ترتیب نقاط", "Point order")
                } else {
                    t("موقعیت کلیک", "Click location")
                },
            );
            title(432, 318, t("تنظیمات کلیک", "Click settings"));
            caption(605, 180, 145, t("دکمهٔ ماوس", "Mouse button"));
            caption(432, 180, 159, t("نوع کلیک", "Click type"));
            caption(605, 256, 145, t("فاصله (میلی‌ثانیه)", "Interval (ms)"));
            d.panel(605, 286, 145, 37, 9, p.field, p.border);
            if self.mode == 2 {
                caption(432, 256, 159, t("نحوهٔ اجرا", "Playback"));
                d.label(
                    t("یک دور به ترتیب", "One pass"),
                    432,
                    286,
                    159,
                    37,
                    self.strong,
                    p.accent,
                    align,
                );
                caption(
                    40,
                    188,
                    325,
                    t("هر خط یک نقطه با قالب X, Y", "One X, Y pair per line"),
                );
            } else {
                caption(432, 256, 159, t("مدت (ثانیه)", "Duration (s)"));
                d.panel(432, 286, 159, 37, 9, p.field, p.border);
            }
            d.panel(40, 241, 325, 96, 10, p.field, p.border);
            if self.mode == 0 {
                let mut pt = zeroed();
                GetPhysicalCursorPos(&mut pt);
                d.panel(180, 249, 44, 44, 22, p.active, p.active);
                d.panel(190, 259, 24, 24, 12, p.active, p.accent);
                d.line(&[(202, 255), (202, 263)], 2, p.accent);
                d.line(&[(202, 279), (202, 287)], 2, p.accent);
                d.line(&[(186, 271), (194, 271)], 2, p.accent);
                d.line(&[(210, 271), (218, 271)], 2, p.accent);
                d.panel(199, 268, 6, 6, 3, p.accent, p.accent);
                d.label(
                    &format!("X  {}     Y  {}", pt.x, pt.y),
                    40,
                    297,
                    325,
                    29,
                    self.mono,
                    p.soft,
                    DT_CENTER,
                );
            }
            if self.scheduled {
                caption(296, 426, 196, t("ساعت شروع", "Start time"));
                caption(40, 426, 182, t("آفست (میلی‌ثانیه)", "Offset (ms)"));
                d.panel(296, 454, 196, 37, 9, p.field, p.border);
                d.panel(40, 454, 182, 37, 9, p.field, p.border);
            } else {
                d.label(
                    t(
                        "شروع فوری با دکمهٔ شروع یا کلید میانبر",
                        "Start immediately with Start or your hotkey",
                    ),
                    40,
                    444,
                    466,
                    42,
                    self.font,
                    p.soft,
                    align,
                );
            }
        }
        d.fill(22, 532, 748, 1, p.border);
        if self.settings {
            d.label(
                t(
                    "تغییرات در همین اجرا اعمال می‌شوند",
                    "Changes apply to this session",
                ),
                22,
                543,
                748,
                32,
                self.strong,
                p.text,
                align,
            );
            let msg = get(w, 13);
            d.label(
                if msg.is_empty() {
                    match self.timing {
                        Timing::Eco => t(
                            "مصرف کمتر پردازنده، با احتمال تأخیر بیشتر",
                            "Lowest CPU use. Timing can vary more.",
                        ),
                        Timing::Balanced => t(
                            "تعادل بین مصرف پردازنده و دقت زمان‌بندی",
                            "Balances timing precision and CPU use.",
                        ),
                        Timing::Ultra => t(
                            "دقت بیشتر در فواصل کوتاه، با مصرف تا یک هستهٔ پردازنده",
                            "Short intervals can use a full CPU core.",
                        ),
                    }
                } else {
                    &msg
                },
                22,
                575,
                748,
                34,
                self.font,
                p.soft,
                align,
            );
        } else {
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
                t("هر نقطه یک بار اجرا می‌شود", "Each point runs once")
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
        }
        BitBlt(target, 0, 0, W, H, mem, 0, 0, SRCCOPY);
        SelectObject(mem, old);
        DeleteObject(bmp);
        DeleteDC(mem);
        if print.is_null() {
            EndPaint(w, &ps);
        }
    }
}
