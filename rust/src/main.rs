#![windows_subsystem = "windows"]
mod engine;

use autoclicker_pro::{clock, delay, micros, parse_clock, sample, DAY};
use engine::{Plan, Point, Progress};
use std::{
    cell::RefCell,
    mem::{size_of, zeroed},
    ptr::{null, null_mut},
    sync::{atomic::Ordering::Relaxed, Arc},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{LibraryLoader::GetModuleHandleW, SystemInformation::GetLocalTime},
    UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};

#[link(name = "user32")]
extern "system" {
    fn MessageBeep(kind: u32) -> i32;
}
const TRAY: u32 = WM_APP + 1;
const KEYS: [(&str, u32); 16] = [
    ("F1", 112),
    ("F2", 113),
    ("F3", 114),
    ("F4", 115),
    ("F5", 116),
    ("F6", 117),
    ("F7", 118),
    ("F8", 119),
    ("F9", 120),
    ("F10", 121),
    ("F11", 122),
    ("F12", 123),
    ("Insert", 45),
    ("Delete", 46),
    ("Home", 36),
    ("End", 35),
];
const ACCENTS: [u32; 3] = [0xb3e742, 0xffb858, 0xff92ca];
type Worker = JoinHandle<Result<String, String>>;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn local_us() -> i64 {
    unsafe {
        let mut t = zeroed();
        GetLocalTime(&mut t);
        let unix = micros();
        let local = ((t.wHour as i64 * 60 + t.wMinute as i64) * 60 + t.wSecond as i64) * 1_000_000;
        let zone = (local - unix.rem_euclid(DAY) + 30_000_000).div_euclid(60_000_000);
        (unix + zone * 60_000_000).rem_euclid(DAY)
    }
}
fn number(s: &str, min: f64, max: f64) -> Option<Duration> {
    let n = s.trim().parse::<f64>().ok()?;
    (min..=max)
        .contains(&n)
        .then(|| Duration::from_micros((n * 1000.0).round() as u64))
}
fn parse_points(s: &str) -> Option<Vec<Option<Point>>> {
    let mut result = vec![];
    for line in s.lines().map(str::trim).filter(|s| !s.is_empty()) {
        let (a, b) = line.split_once(',')?;
        result.push(Some((a.trim().parse().ok()?, b.trim().parse().ok()?)));
    }
    (!result.is_empty()).then_some(result)
}

#[derive(Default)]
struct App {
    en: bool,
    light: bool,
    accent: usize,
    top: bool,
    sound: bool,
    log: bool,
    mode: usize,
    button: usize,
    double: bool,
    jitter: bool,
    scheduled: bool,
    key: usize,
    registered: bool,
    picking: bool,
    tray: bool,
    dry: bool,
    bg: isize,
    font: isize,
    heading: isize,
    worker: Option<Worker>,
    progress: Arc<Progress>,
    due: Option<Instant>,
    ntp: Option<JoinHandle<Option<(i64, i64)>>>,
    correction: i64,
    total: u64,
}
thread_local! { static APP:RefCell<App> = RefCell::new(App::default()); }

unsafe fn set(w: HWND, id: i32, s: &str) {
    SetWindowTextW(GetDlgItem(w, id), wide(s).as_ptr());
}
unsafe fn get(w: HWND, id: i32) -> String {
    let h = GetDlgItem(w, id);
    let mut v = vec![0; GetWindowTextLengthW(h) as usize + 1];
    let n = GetWindowTextW(h, v.as_mut_ptr(), v.len() as i32);
    String::from_utf16_lossy(&v[..n as usize])
}
unsafe fn control(
    w: HWND,
    id: i32,
    kind: &str,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    font: isize,
) {
    let style = match kind {
        "EDIT" if id == 30 => {
            WS_TABSTOP
                | WS_VSCROLL
                | ES_MULTILINE as u32
                | ES_AUTOVSCROLL as u32
                | ES_WANTRETURN as u32
        }
        "EDIT" => WS_TABSTOP | ES_AUTOHSCROLL as u32 | ES_CENTER as u32,
        "BUTTON" => WS_TABSTOP,
        _ => 0,
    };
    let h = CreateWindowExW(
        if kind == "EDIT" { WS_EX_CLIENTEDGE } else { 0 },
        wide(kind).as_ptr(),
        null(),
        WS_CHILD | WS_VISIBLE | style,
        x,
        y,
        width,
        height,
        w,
        id as HMENU,
        GetModuleHandleW(null()),
        null(),
    );
    SendMessageW(h, WM_SETFONT, font as usize, 1);
}
unsafe fn font(size: i32, weight: i32) -> isize {
    CreateFontW(
        -size,
        0,
        0,
        0,
        weight,
        0,
        0,
        0,
        1,
        0,
        0,
        5,
        0,
        wide("Segoe UI").as_ptr(),
    ) as isize
}
unsafe fn notify(w: HWND, cmd: u32) -> bool {
    let mut data: NOTIFYICONDATAW = zeroed();
    data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    data.hWnd = w;
    data.uID = 1;
    data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    data.hIcon = LoadIconW(null_mut(), IDI_APPLICATION);
    data.uCallbackMessage = TRAY;
    let title = wide("AutoClicker Pro");
    data.szTip[..title.len()].copy_from_slice(&title);
    Shell_NotifyIconW(cmd, &data) != 0
}

impl App {
    fn tr<'a>(&self, fa: &'a str, en: &'a str) -> &'a str {
        if self.en {
            en
        } else {
            fa
        }
    }
    unsafe fn init(&mut self, w: HWND) {
        self.sound = true;
        self.font = font(16, 400);
        self.heading = font(22, 650);
        self.theme(w);
        for (id, x, y, b, h) in [
            (1, 22, 16, 270, 34),
            (2, 302, 19, 193, 29),
            (3, 22, 70, 310, 25),
            (4, 364, 70, 310, 25),
            (5, 22, 158, 165, 24),
            (6, 194, 158, 146, 24),
            (7, 364, 158, 190, 24),
            (8, 22, 238, 198, 24),
            (9, 231, 238, 115, 24),
            (10, 364, 302, 308, 24),
            (11, 22, 355, 320, 27),
            (12, 22, 453, 650, 25),
            (13, 22, 489, 650, 26),
            (14, 22, 569, 650, 24),
        ] {
            control(
                w,
                id,
                "STATIC",
                x,
                y,
                b,
                h,
                if id == 1 || id == 2 {
                    self.heading
                } else {
                    self.font
                },
            );
        }
        for (id, x, y, b, h) in [
            (20, 22, 184, 155, 31),
            (21, 194, 184, 142, 31),
            (22, 22, 264, 198, 32),
            (23, 231, 264, 105, 32),
            (30, 364, 184, 308, 112),
        ] {
            control(w, id, "EDIT", x, y, b, h, self.font);
        }
        for (id, x, y, b) in [
            (40, 498, 14, 82),
            (41, 586, 14, 86),
            (42, 22, 99, 152),
            (43, 181, 99, 155),
            (44, 364, 99, 194),
            (45, 564, 99, 108),
            (46, 22, 309, 154),
            (47, 182, 309, 154),
            (48, 564, 145, 108),
            (49, 364, 347, 148),
            (50, 520, 347, 152),
            (51, 22, 397, 152),
            (52, 181, 397, 155),
            (53, 364, 397, 148),
            (54, 520, 397, 152),
            (55, 22, 522, 314),
            (56, 364, 522, 148),
            (57, 520, 522, 152),
        ] {
            control(w, id, "BUTTON", x, y, b, 36, self.font);
        }
        set(w, 1, "AutoClicker Pro    /    2.0");
        set(w, 20, "100");
        set(w, 21, "0");
        set(w, 22, &clock(local_us() + 60_000_000));
        set(w, 23, "0");
        set(w, 11, "ntp.time.ir    —");
        self.key = 5;
        self.register(w);
        self.labels(w);
        SetTimer(w, 1, 50, None);
    }

    unsafe fn theme(&mut self, w: HWND) {
        if self.bg != 0 {
            DeleteObject(self.bg as _);
        }
        self.bg = CreateSolidBrush(if self.light { 0xf8f6f2 } else { 0x251b13 }) as isize;
        InvalidateRect(w, null(), 1);
    }
    unsafe fn register(&mut self, w: HWND) {
        if self.registered {
            UnregisterHotKey(w, 1);
        }
        self.registered = RegisterHotKey(w, 1, MOD_NOREPEAT, KEYS[self.key].1) != 0;
        set(
            w,
            13,
            if self.registered {
                ""
            } else {
                self.tr("میانبر در دسترس نیست", "Shortcut unavailable")
            },
        );
    }
    unsafe fn labels(&self, w: HWND) {
        let t = |a, b| self.tr(a, b);
        let on = |v| if v { "  ✓" } else { "" };
        set(w, 3, t("تنظیمات کلیک", "Click settings"));
        set(w, 4, t("موقعیت و ترتیب", "Position and sequence"));
        set(w, 5, t("فاصله (ms)", "Interval (ms)"));
        set(w, 6, t("مدت (ثانیه)", "Duration (s)"));
        set(w, 7, t("مختصات", "Coordinates"));
        set(w, 8, t("زمان محلی", "Local start time"));
        set(w, 9, t("آفست (ms)", "Offset (ms)"));
        set(
            w,
            10,
            t("هر خط یک نقطه   X, Y", "One point per line     X, Y"),
        );
        set(w, 40, t("English", "فارسی"));
        set(
            w,
            41,
            if self.light {
                t("تاریک", "Dark")
            } else {
                t("روشن", "Light")
            },
        );
        set(
            w,
            42,
            [t("چپ", "Left"), t("راست", "Right"), t("وسط", "Middle")][self.button],
        );
        set(
            w,
            43,
            if self.double {
                t("دوبار", "Double")
            } else {
                t("یک بار", "Single")
            },
        );
        set(
            w,
            44,
            [
                t("مکان فعلی", "Follow cursor"),
                t("نقطه ثابت", "Fixed point"),
                t("توالی نقاط", "Sequence"),
            ][self.mode],
        );
        set(w, 45, t("انتخاب", "Pick"));
        set(
            w,
            46,
            if self.scheduled {
                t("زمان‌بندی", "Scheduled")
            } else {
                t("فوری", "Immediate")
            },
        );
        set(
            w,
            47,
            &format!("{}{}", t("تصادفی", "Jitter"), on(self.jitter)),
        );
        set(w, 48, t("پاک کردن", "Clear"));
        set(w, 49, &format!("{}{}", t("صدا", "Sound"), on(self.sound)));
        set(w, 50, &format!("CSV{}", on(self.log)));
        set(w, 51, t("بررسی زمان", "Check NTP"));
        set(w, 52, t("حذف تصحیح", "Reset NTP"));
        set(
            w,
            53,
            &format!("{}{}", t("روی پنجره‌ها", "On top"), on(self.top)),
        );
        set(
            w,
            54,
            &format!(
                "{}  {} {}",
                t("میانبر", "Hotkey"),
                KEYS[self.key].0,
                if self.registered { "" } else { "!" }
            ),
        );
        set(
            w,
            55,
            if self.worker.is_some() {
                t("توقف", "Stop")
            } else {
                t("شروع", "Start")
            },
        );
        set(w, 56, t("تست بدون کلیک", "Timing test"));
        set(
            w,
            57,
            [t("سبز", "Green"), t("آبی", "Blue"), t("بنفش", "Purple")][self.accent],
        );
        set(
            w,
            14,
            t(
                "مدت صفر یعنی نامحدود • برای خروج راست‌کلیک روی آیکون کنار ساعت",
                "0 s = unlimited    •    Close to tray    •    Right-click tray icon to exit",
            ),
        );
        EnableWindow(
            GetDlgItem(w, 55),
            (!self.picking && self.ntp.is_none()) as i32,
        );
        for id in [
            20, 21, 22, 23, 30, 42, 43, 44, 45, 46, 47, 48, 50, 51, 52, 54, 56,
        ] {
            EnableWindow(
                GetDlgItem(w, id),
                (self.worker.is_none()
                    && !(self.ntp.is_some() && (id == 51 || id == 52 || id == 56)))
                    as i32,
            );
        }
    }
    unsafe fn plan(&self, w: HWND, dry: bool) -> Result<Plan, &'static str> {
        let interval = number(&get(w, 20), 0.1, 3_600_000.).ok_or("Interval: 0.1 – 3600000 ms")?;
        if dry {
            return Ok(Plan {
                points: vec![None],
                repeat: true,
                wait: Duration::ZERO,
                interval,
                limit: Some(Duration::from_secs(2)),
                button: 0,
                double: false,
                jitter: false,
                dry: true,
                log: false,
            });
        }
        let points = if self.mode == 0 {
            vec![None]
        } else {
            let v = parse_points(&get(w, 30)).ok_or("X, Y")?;
            if self.mode == 1 && v.len() != 1 {
                return Err("Fixed: 1 point");
            }
            v
        };
        let duration = get(w, 21).trim().parse::<f64>().map_err(|_| "Duration")?;
        let limit = if duration == 0.0 || self.mode == 2 {
            None
        } else {
            Some(
                number(&(duration * 1000.).to_string(), 1., 86400000.)
                    .ok_or("Duration: 0 – 86400 s")?,
            )
        };
        let wait = if self.scheduled {
            let target = parse_clock(get(w, 22).trim()).ok_or("HH:MM:SS.ffffff")?;
            let offset = get(w, 23).trim().parse::<f64>().map_err(|_| "Offset")?;
            if !(-60000.0..=60000.0).contains(&offset) {
                return Err("Offset: ±60000 ms");
            }
            Duration::from_micros(delay(
                local_us(),
                target,
                self.correction,
                (offset * 1000.).round() as i64,
            ) as u64)
        } else {
            Duration::ZERO
        };
        Ok(Plan {
            points,
            repeat: self.mode != 2,
            wait,
            interval,
            limit,
            button: self.button,
            double: self.double,
            jitter: self.jitter,
            dry,
            log: self.log,
        })
    }
    unsafe fn toggle(&mut self, w: HWND, dry: bool) {
        if self.worker.is_some() {
            self.progress.stop.store(true, Relaxed);
            return;
        }
        if self.picking || self.ntp.is_some() {
            return;
        }
        if !dry && !self.registered {
            set(
                w,
                13,
                self.tr(
                    "ابتدا میانبر توقف را فعال کنید",
                    "Choose an available stop hotkey first",
                ),
            );
            return;
        }
        let plan = match self.plan(w, dry) {
            Ok(v) => v,
            Err(e) => {
                set(w, 13, e);
                return;
            }
        };
        self.dry = dry;
        self.progress = Arc::new(Progress::default());
        let p = self.progress.clone();
        let start = Instant::now();
        self.due = Some(start + plan.wait);
        self.worker = Some(thread::spawn(move || engine::run(plan, p, start)));
        if self.sound {
            MessageBeep(0);
        }
        set(w, 13, "");
        self.labels(w);
    }
    unsafe fn tick(&mut self, w: HWND) {
        set(w, 2, &clock(local_us() + self.correction));
        if self.ntp.as_ref().is_some_and(|j| j.is_finished()) {
            if let Some((delta, rtt)) = self.ntp.take().unwrap().join().ok().flatten() {
                self.correction = delta;
                set(
                    w,
                    11,
                    &format!(
                        "NTP {:+.3} ms    RTT {:.2} ms",
                        delta as f64 / 1000.,
                        rtt as f64 / 1000.
                    ),
                );
            } else {
                self.correction = 0;
                set(w, 11, self.tr("زمان دریافت نشد", "NTP unavailable"));
            }
            self.labels(w);
        }
        if self.picking {
            if GetAsyncKeyState(VK_ESCAPE as i32) < 0 {
                self.picking = false;
                self.labels(w);
                set(w, 13, "");
            } else if GetAsyncKeyState(VK_SPACE as i32) < 0 {
                let mut pt = zeroed();
                if GetPhysicalCursorPos(&mut pt) != 0 {
                    let mut s = if self.mode == 2 {
                        get(w, 30)
                    } else {
                        String::new()
                    };
                    if !s.is_empty() {
                        s.push_str("\r\n");
                    }
                    s.push_str(&format!("{}, {}", pt.x, pt.y));
                    set(w, 30, &s);
                    if self.mode == 0 {
                        self.mode = 1;
                    }
                    self.picking = false;
                    set(w, 13, "");
                    self.labels(w);
                }
            }
            return;
        }
        if self.worker.as_ref().is_some_and(|j| j.is_finished()) {
            let result = self
                .worker
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err("Worker error".into()));
            if !self.dry {
                self.total += self.progress.count.load(Relaxed);
            }
            set(w, 13, &result.unwrap_or_else(|e| e));
            if self.sound {
                MessageBeep(0);
            }
            self.labels(w);
        }
        let active = self.worker.is_some();
        let count = if active {
            self.progress.count.load(Relaxed)
        } else {
            0
        };
        let state = if !active {
            self.tr("آماده", "Ready").to_owned()
        } else if self.dry {
            "TEST".to_owned()
        } else if self.progress.active.load(Relaxed) {
            self.tr("در حال اجرا", "Running").to_owned()
        } else {
            format!(
                "T − {}",
                clock(
                    self.due
                        .unwrap()
                        .saturating_duration_since(Instant::now())
                        .as_micros() as i64
                )
            )
        };
        set(
            w,
            12,
            &format!(
                "{}       {}  {}       {}  {} µs",
                state,
                self.tr("کلیک", "Clicks"),
                self.total + if self.dry { 0 } else { count },
                self.tr("تأخیر", "Late"),
                self.progress.late.load(Relaxed)
            ),
        );
    }
    unsafe fn command(&mut self, w: HWND, id: i32) {
        match id {
            40 => self.en = !self.en,
            41 => {
                self.light = !self.light;
                self.theme(w);
            }
            42 => self.button = (self.button + 1) % 3,
            43 => self.double = !self.double,
            44 => self.mode = (self.mode + 1) % 3,
            45 => {
                self.picking = !self.picking;
                set(
                    w,
                    13,
                    if self.picking {
                        self.tr(
                            "ماوس را حرکت دهید و فاصله را بزنید • لغو با Esc",
                            "Move mouse, then Space to pick or Esc to cancel",
                        )
                    } else {
                        ""
                    },
                );
                SetFocus(w);
            }
            46 => self.scheduled = !self.scheduled,
            47 => self.jitter = !self.jitter,
            48 => set(w, 30, ""),
            49 => self.sound = !self.sound,
            50 => self.log = !self.log,
            51 => {
                self.ntp = Some(thread::spawn(sample));
                set(w, 11, "ntp.time.ir …");
            }
            52 => {
                self.correction = 0;
                set(w, 11, "ntp.time.ir    —");
            }
            53 => {
                self.top = !self.top;
                SetWindowPos(
                    w,
                    if self.top {
                        HWND_TOPMOST
                    } else {
                        HWND_NOTOPMOST
                    },
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE,
                );
            }
            54 => {
                self.key = (self.key + 1) % KEYS.len();
                self.register(w);
            }
            55 | 56 => {
                self.toggle(w, id == 56);
                return;
            }
            57 => {
                self.accent = (self.accent + 1) % 3;
                InvalidateRect(w, null(), 1);
            }
            _ => return,
        }
        self.labels(w);
    }
    unsafe fn cleanup(&mut self, w: HWND) {
        self.progress.stop.store(true, Relaxed);
        if let Some(j) = self.worker.take() {
            let _ = j.join();
        }
        if self.tray {
            notify(w, NIM_DELETE);
        }
        UnregisterHotKey(w, 1);
        KillTimer(w, 1);
        for h in [self.bg, self.font, self.heading] {
            DeleteObject(h as _);
        }
    }
}

unsafe extern "system" fn proc(w: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_DESTROY {
        PostQuitMessage(0);
        return 0;
    }
    if msg == WM_APP + 2 {
        if !APP.with(|cell| cell.try_borrow_mut().map(|mut a| a.cleanup(w)).is_ok()) {
            return 0;
        }
        DestroyWindow(w);
        return 0;
    }
    let result = APP.with(|cell| {
        let mut a = cell.try_borrow_mut().ok()?;
        match msg {
            WM_CREATE => a.init(w),
            WM_COMMAND if wp >> 16 == 0 => a.command(w, (wp & 65535) as i32),
            WM_HOTKEY => a.toggle(w, false),
            WM_TIMER => a.tick(w),
            WM_ERASEBKGND if a.bg != 0 => {
                let mut rect = zeroed();
                GetClientRect(w, &mut rect);
                FillRect(wp as _, &rect, a.bg as _);
                return Some(1);
            }
            WM_CTLCOLORSTATIC if a.bg != 0 => {
                let id = GetDlgCtrlID(lp as HWND);
                let color = if a.light {
                    0x372519
                } else if matches!(id, 1 | 2 | 12) {
                    ACCENTS[a.accent]
                } else {
                    0xf4eae1
                };
                SetTextColor(wp as _, color);
                SetBkMode(wp as _, TRANSPARENT as i32);
                return Some(a.bg);
            }
            WM_CLOSE => {
                a.picking = false;
                a.labels(w);
                if notify(w, NIM_ADD) {
                    a.tray = true;
                    ShowWindow(w, SW_HIDE);
                } else {
                    PostMessageW(w, WM_APP + 2, 0, 0);
                }
            }
            TRAY if lp as u32 == WM_LBUTTONUP => {
                notify(w, NIM_DELETE);
                a.tray = false;
                ShowWindow(w, SW_RESTORE);
                SetForegroundWindow(w);
            }
            TRAY if lp as u32 == WM_RBUTTONUP => {
                let menu = CreatePopupMenu();
                AppendMenuW(menu, MF_STRING, 1, wide(a.tr("باز کردن", "Open")).as_ptr());
                AppendMenuW(
                    menu,
                    MF_STRING,
                    2,
                    wide(a.tr("شروع / توقف", "Start / Stop")).as_ptr(),
                );
                AppendMenuW(menu, MF_STRING, 3, wide(a.tr("خروج", "Exit")).as_ptr());
                let mut pt = zeroed();
                GetCursorPos(&mut pt);
                SetForegroundWindow(w);
                let cmd = TrackPopupMenu(
                    menu,
                    TPM_RETURNCMD | TPM_RIGHTBUTTON,
                    pt.x,
                    pt.y,
                    0,
                    w,
                    null(),
                );
                DestroyMenu(menu);
                match cmd {
                    1 => {
                        PostMessageW(w, TRAY, 0, WM_LBUTTONUP as isize);
                    }
                    2 => a.toggle(w, false),
                    3 => {
                        PostMessageW(w, WM_APP + 2, 0, 0);
                    }
                    _ => {}
                }
            }
            _ => return None,
        }
        Some(0)
    });
    result.unwrap_or_else(|| DefWindowProcW(w, msg, wp, lp))
}

unsafe fn create() -> HWND {
    let class = wide("AutoClickerProRust");
    let instance = GetModuleHandleW(null());
    let mut wc: WNDCLASSW = zeroed();
    wc.lpfnWndProc = Some(proc);
    wc.hInstance = instance;
    wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
    wc.hIcon = LoadIconW(null_mut(), IDI_APPLICATION);
    wc.lpszClassName = class.as_ptr();
    RegisterClassW(&wc);
    let style = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: 694,
        bottom: 606,
    };
    AdjustWindowRect(&mut rect, style, 0);
    CreateWindowExW(
        0,
        class.as_ptr(),
        wide("AutoClicker Pro 2.0").as_ptr(),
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
            if IsDialogMessageW(w, &msg) == 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn input_validation() {
        assert_eq!(
            parse_points("-20, 42\r\n1,2"),
            Some(vec![Some((-20, 42)), Some((1, 2))])
        );
        assert!(parse_points("1, bad").is_none());
        assert!(number("NaN", 0.1, 100.).is_none());
        assert_eq!(number("0.125", 0.1, 100.), Some(Duration::from_micros(125)));
    }
    #[test]
    fn hidden_window() {
        unsafe {
            let w = create();
            assert!(!w.is_null());
            assert_eq!(get(w, 20), "100");
            SendMessageW(w, WM_COMMAND, 40, 0);
            assert_eq!(get(w, 55), "Start");
            SendMessageW(w, WM_COMMAND, 49, 0);
            SendMessageW(w, WM_COMMAND, 56, 0);
            assert_eq!(get(w, 55), "Stop");
            SendMessageW(w, WM_COMMAND, 55, 0);
            APP.with(|cell| assert!(cell.borrow().progress.stop.load(Relaxed)));
            SendMessageW(w, WM_APP + 2, 0, 0);
        }
    }
}
