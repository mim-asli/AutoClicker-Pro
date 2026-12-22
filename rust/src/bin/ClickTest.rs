#![windows_subsystem = "windows"]

use std::{
    cell::RefCell,
    io::{BufWriter, Write},
    mem::zeroed,
    ptr::{null, null_mut},
    time::Instant,
};
use windows_sys::Win32::{
    Foundation::*, Graphics::Gdi::*, System::LibraryLoader::GetModuleHandleW,
    UI::WindowsAndMessaging::*,
};

const W: i32 = 800;
const H: i32 = 612;
const DURATIONS: [u64; 4] = [1, 5, 10, 30];

struct Hit {
    us: u64,
    unix: i64,
    x: i32,
    y: i32,
    key: &'static str,
}
struct Test {
    seconds: u64,
    start: Option<Instant>,
    hits: Vec<Hit>,
    bins: [usize; 64],
    finished: bool,
    last: String,
}
impl Test {
    fn new(seconds: u64) -> Self {
        Self {
            seconds,
            start: None,
            hits: Vec::new(),
            bins: [0; 64],
            finished: false,
            last: String::new(),
        }
    }
    fn elapsed(&self, now: Instant) -> u64 {
        self.start
            .map_or(0, |s| now.saturating_duration_since(s).as_micros() as u64)
            .min(self.seconds * 1_000_000)
    }
    fn update(&mut self, now: Instant) {
        if self.elapsed(now) >= self.seconds * 1_000_000 {
            self.finished = true;
        }
    }
    fn record(&mut self, now: Instant, x: i32, y: i32, key: &'static str) {
        self.update(now);
        if self.finished || !(24..776).contains(&x) || !(183..407).contains(&y) {
            return;
        }
        self.start.get_or_insert(now);
        let us = self.elapsed(now);
        self.bins[(us * 64 / (self.seconds * 1_000_000)) as usize] += 1;
        self.hits.push(Hit {
            us,
            unix: autoclicker_pro::micros(),
            x,
            y,
            key,
        });
    }
    fn average(&self) -> Option<f64> {
        if self.hits.len() < 2 {
            return None;
        }
        Some(self.hits.last()?.us as f64 / (self.hits.len() - 1) as f64 / 1000.)
    }
    fn csv(&self, mut out: impl Write) -> std::io::Result<()> {
        writeln!(
            out,
            "number,received_unix_us,elapsed_us,gap_us,button,client_x,client_y"
        )?;
        for (i, h) in self.hits.iter().enumerate() {
            let gap = if i == 0 {
                String::new()
            } else {
                (h.us - self.hits[i - 1].us).to_string()
            };
            writeln!(
                out,
                "{},{},{},{},{},{},{}",
                i + 1,
                h.unix,
                h.us,
                gap,
                h.key,
                h.x,
                h.y
            )?;
        }
        out.flush()
    }
    fn export(&mut self) {
        let name = format!("ClickTest-{}.csv", autoclicker_pro::micros());
        let save = || -> std::io::Result<()> {
            let folder = std::env::var_os("LOCALAPPDATA")
                .ok_or_else(|| std::io::Error::other("LOCALAPPDATA"))?;
            let path = std::path::PathBuf::from(folder).join("ClickTest");
            std::fs::create_dir_all(&path)?;
            let file = std::fs::File::create_new(path.join(&name))?;
            self.csv(BufWriter::new(file))
        };
        self.last = match save() {
            Ok(()) => format!("%LOCALAPPDATA%\\ClickTest\\{name}"),
            Err(e) => e.to_string(),
        };
    }
}
thread_local! {static TEST:RefCell<Test>=RefCell::new(Test::new(10));}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn rgb(c: u32) -> u32 {
    (c & 255) << 16 | (c & 0xff00) | c >> 16
}
const DARK: u32 = 0x0b121e;
const CARD: u32 = 0x162234;
const SOFT: u32 = 0xafc0d5;
const WHITE: u32 = 0xf2f7ff;
const MINT: u32 = 0x56e4bd;
struct Canvas(HDC);
impl Canvas {
    unsafe fn panel(&self, x: i32, y: i32, w: i32, h: i32, r: i32, color: u32, border: u32) {
        let brush = CreateSolidBrush(rgb(color));
        let pen = CreatePen(PS_SOLID, 1, rgb(border));
        let b = SelectObject(self.0, brush);
        let p = SelectObject(self.0, pen);
        RoundRect(self.0, x, y, x + w, y + h, r * 2, r * 2);
        SelectObject(self.0, p);
        SelectObject(self.0, b);
        DeleteObject(pen);
        DeleteObject(brush);
    }
    unsafe fn text(&self, s: &str, x: i32, y: i32, w: i32, h: i32, size: i32, c: u32) {
        let font = CreateFontW(
            -size,
            0,
            0,
            0,
            if size > 17 { 650 } else { 450 },
            0,
            0,
            0,
            1,
            0,
            0,
            5,
            0,
            wide("Segoe UI").as_ptr(),
        );
        let old = SelectObject(self.0, font);
        SetTextColor(self.0, rgb(c));
        SetBkMode(self.0, TRANSPARENT as i32);
        DrawTextW(
            self.0,
            wide(s).as_ptr(),
            -1,
            &mut RECT {
                left: x,
                top: y,
                right: x + w,
                bottom: y + h,
            },
            DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS,
        );
        SelectObject(self.0, old);
        DeleteObject(font);
    }
    unsafe fn render(&self, t: &Test, now: Instant) {
        let elapsed = t.elapsed(now);
        let count = t.hits.len();
        let active = count > 0 && !t.finished;
        let cps = if elapsed == 0 {
            0.
        } else {
            count as f64 * 1e6 / elapsed as f64
        };
        let left = t.seconds as f64 - elapsed as f64 / 1e6;
        self.panel(0, 0, W, H, 0, DARK, DARK);
        self.panel(24, 19, 40, 40, 12, MINT, MINT);
        self.panel(32, 27, 24, 24, 12, MINT, DARK);
        self.panel(39, 34, 10, 10, 5, DARK, DARK);
        self.text("Click Test", 71, 15, 126, 46, 25, WHITE);
        self.text("مدت آزمون (ثانیه)", 390, 20, 140, 39, 16, SOFT);
        for (i, n) in DURATIONS.iter().enumerate() {
            let x = 536 + i as i32 * 61;
            let selected = t.seconds == *n;
            self.panel(
                x,
                20,
                56,
                38,
                10,
                if selected { MINT } else { CARD },
                if selected { MINT } else { CARD },
            );
            self.text(
                &n.to_string(),
                x,
                20,
                56,
                38,
                18,
                if selected { DARK } else { WHITE },
            );
        }
        let avg = t.average().map_or("—".to_owned(), |ms| format!("{ms:.3}"));
        for (i, (label, value)) in [
            ("زمان باقی‌مانده (s)", format!("{left:.2}")),
            ("میانگین فاصله (ms)", avg),
            ("کلیک در ثانیه", format!("{cps:.2}")),
            ("تعداد کلیک", count.to_string()),
        ]
        .iter()
        .enumerate()
        {
            let x = 24 + i as i32 * 191;
            self.panel(x, 78, 179, 89, 13, CARD, 0x243449);
            self.text(label, x, 84, 179, 27, 16, SOFT);
            self.text(
                value,
                x,
                111,
                179,
                47,
                28,
                if i == 3 { MINT } else { WHITE },
            );
        }
        self.panel(
            24,
            183,
            752,
            224,
            18,
            if active { 0x103536 } else { 0x112b32 },
            MINT,
        );
        let fraction = elapsed as f64 / (t.seconds * 1_000_000) as f64;
        self.panel(58, 381, 684, 5, 2, 0x295058, 0x295058);
        if elapsed > 0 {
            self.panel(58, 381, (684. * fraction) as i32, 5, 2, MINT, MINT);
        }
        let big = if t.finished {
            "آزمون تمام شد".to_string()
        } else if active {
            count.to_string()
        } else {
            "برای شروع اینجا کلیک کن".to_string()
        };
        self.text(&big, 35, 213, 730, 84, if active { 50 } else { 33 }, MINT);
        let hint = if t.finished {
            "کلیک‌های بعدی شمارش نمی‌شوند. برای تکرار، بازنشانی را بزن."
        } else if active {
            "کلیک‌ها را داخل این کادر ادامه بده"
        } else {
            "کلیک چپ، راست یا وسط ماوس • زمان‌گیری از اولین کلیک"
        };
        self.text(hint, 36, 302, 728, 36, 18, WHITE);
        self.panel(24, 424, 752, 94, 12, CARD, CARD);
        self.text("تعداد کلیک در ۶۴ بازهٔ مساوی", 490, 427, 280, 29, 15, SOFT);
        self.text(
            &format!("{:.2} s / {:.0} s", elapsed as f64 / 1e6, t.seconds),
            28,
            427,
            140,
            29,
            15,
            SOFT,
        );
        let peak = (*t.bins.iter().max().unwrap()).max(1);
        for (i, n) in t.bins.iter().enumerate() {
            let h = if *n == 0 {
                2
            } else {
                4 + (40 * n / peak) as i32
            };
            self.panel(
                49 + i as i32 * 11,
                505 - h,
                7,
                h,
                2,
                if *n == 0 { 0x344963 } else { MINT },
                CARD,
            );
        }
        for (x, label, enabled) in [(24, "ذخیره CSV", t.finished), (166, "بازنشانی", !active)]
        {
            self.panel(x, 540, 130, 46, 10, CARD, 0x324962);
            self.text(
                label,
                x,
                540,
                130,
                46,
                17,
                if enabled { WHITE } else { 0x65768e },
            );
        }
        self.text(
            if t.last.is_empty() {
                "فقط فشردن دکمه در کادر سبز ثبت می‌شود"
            } else {
                &t.last
            },
            302,
            532,
            480,
            60,
            15,
            SOFT,
        );
    }
}

unsafe extern "system" fn proc(w: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    let now = Instant::now();
    match msg {
        WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN => {
            let x = lp as i16 as i32;
            let y = (lp >> 16) as i16 as i32;
            TEST.with(|c| {
                let mut t = c.borrow_mut();
                if (183..407).contains(&y) {
                    let first = t.start.is_none();
                    t.record(
                        now,
                        x,
                        y,
                        match msg {
                            WM_RBUTTONDOWN => "right",
                            WM_MBUTTONDOWN => "middle",
                            _ => "left",
                        },
                    );
                    if first && t.start.is_some() {
                        SetTimer(w, 1, 40, None);
                        InvalidateRect(w, null(), 0);
                    }
                } else if msg == WM_LBUTTONDOWN && (t.start.is_none() || t.finished) {
                    if (20..58).contains(&y) {
                        for (i, n) in DURATIONS.iter().enumerate() {
                            let a = 536 + i as i32 * 61;
                            if (a..a + 56).contains(&x) {
                                *t = Test::new(*n);
                            }
                        }
                    } else if (540..586).contains(&y) {
                        if (166..296).contains(&x) {
                            *t = Test::new(t.seconds);
                        }
                        if (24..154).contains(&x) && t.finished {
                            t.export();
                        }
                    }
                    InvalidateRect(w, null(), 0);
                }
            });
        }
        WM_TIMER => {
            TEST.with(|c| {
                let mut t = c.borrow_mut();
                t.update(now);
                if t.finished {
                    KillTimer(w, 1);
                }
            });
            InvalidateRect(w, null(), 0);
        }
        WM_ERASEBKGND => return 1,
        WM_PAINT | WM_PRINTCLIENT => {
            let mut ps = zeroed();
            let target = if msg == WM_PAINT {
                BeginPaint(w, &mut ps)
            } else {
                wp as HDC
            };
            let dc = CreateCompatibleDC(target);
            let bmp = CreateCompatibleBitmap(target, W, H);
            let old = SelectObject(dc, bmp);
            TEST.with(|c| Canvas(dc).render(&c.borrow(), now));
            BitBlt(target, 0, 0, W, H, dc, 0, 0, SRCCOPY);
            SelectObject(dc, old);
            DeleteObject(bmp);
            DeleteDC(dc);
            if msg == WM_PAINT {
                EndPaint(w, &ps);
            }
        }
        WM_DESTROY => PostQuitMessage(0),
        _ => return DefWindowProcW(w, msg, wp, lp),
    }
    0
}

unsafe fn create() -> HWND {
    let class = wide("AutoClickerPro.ClickTest");
    let instance = GetModuleHandleW(null());
    let mut wc: WNDCLASSW = zeroed();
    wc.lpfnWndProc = Some(proc);
    wc.hInstance = instance;
    wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
    wc.lpszClassName = class.as_ptr();
    // Omit CS_DBLCLKS so a double click produces two button-down messages.
    RegisterClassW(&wc);
    let style = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: W,
        bottom: H,
    };
    AdjustWindowRect(&mut rect, style, 0);
    CreateWindowExW(
        0,
        class.as_ptr(),
        wide("Click Test   •   AutoClicker Pro").as_ptr(),
        style,
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        rect.right - rect.left,
        rect.bottom - rect.top,
        null_mut(),
        null_mut(),
        instance,
        null(),
    )
}
fn main() {
    unsafe {
        let w = create();
        if w.is_null() {
            return;
        }
        ShowWindow(w, SW_SHOW);
        let mut msg = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    #[test]
    fn boundaries_and_csv() {
        let mut t = Test::new(1);
        let start = Instant::now();
        t.record(start, 4, 250, "left");
        assert!(t.start.is_none());
        for i in 0..=1000 {
            t.record(start + Duration::from_millis(i), 44, 250, "left");
        }
        assert_eq!(t.hits.len(), 1000);
        assert_eq!(t.bins.iter().sum::<usize>(), 1000);
        assert_eq!(t.average(), Some(1.0));
        assert!(t.finished);
        let mut out = Vec::new();
        t.csv(&mut out).unwrap();
        let csv = String::from_utf8(out).unwrap();
        assert_eq!(csv.lines().count(), 1001);
        assert!(csv
            .lines()
            .last()
            .unwrap()
            .ends_with(",999000,1000,left,44,250"));
    }
    #[test]
    fn receive_mouse_messages() {
        unsafe {
            let w = create();
            assert!(!w.is_null());
            for m in [
                WM_LBUTTONDOWN,
                WM_LBUTTONDOWN,
                WM_RBUTTONDOWN,
                WM_MBUTTONDOWN,
            ] {
                SendMessageW(w, m, 0, (250 << 16) | 300);
            }
            TEST.with(|c| assert_eq!(c.borrow().hits.len(), 4));
            DestroyWindow(w);
        }
    }
}
