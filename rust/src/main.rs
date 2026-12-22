#![windows_subsystem = "windows"]
mod engine;
mod picker;
mod view;

use autoclicker_pro::{clock, delay, micros, parse_clock, sample, DAY};
use engine::{Plan, Point, Progress, Timing};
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
struct Profile {
    inputs: [String; 4],
    button: usize,
    double: bool,
    jitter: bool,
    scheduled: bool,
}

#[derive(Default)]
struct App {
    timing: Timing,
    settings: bool,
    auto_mode: usize,
    other: Profile,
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
    overlay: isize,
    pressed_point: Option<Point>,
    tray: bool,
    dry: bool,
    bg: isize,
    strong: isize,
    small: isize,
    mono: isize,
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
    if id == 13 {
        InvalidateRect(w, null(), 0);
    }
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
        "BUTTON" => WS_TABSTOP | BS_OWNERDRAW as u32,
        _ => 0,
    };
    let h = CreateWindowExW(
        0,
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
    unsafe fn plan(&self, w: HWND, dry: bool) -> Result<Plan, &'static str> {
        let interval = number(&get(w, 20), 0.1, 3_600_000.).ok_or("Interval: 0.1 – 3600000 ms")?;
        if dry {
            return Ok(Plan {
                timing: self.timing,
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
        let duration = if self.mode == 2 {
            0.0
        } else {
            get(w, 21).trim().parse::<f64>().map_err(|_| "Duration")?
        };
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
            timing: self.timing,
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
        if self.settings || self.picking || self.ntp.is_some() {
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
        if !self.tray && IsIconic(w) == 0 {
            for r in [
                RECT {
                    left: 276,
                    top: 18,
                    right: 524,
                    bottom: 57,
                },
                RECT {
                    left: 40,
                    top: 286,
                    right: 365,
                    bottom: 332,
                },
                RECT {
                    left: 22,
                    top: 542,
                    right: 380,
                    bottom: 616,
                },
            ] {
                InvalidateRect(w, &r, 0);
            }
        }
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
        set(w, 12, &state);
    }
    unsafe fn command(&mut self, w: HWND, id: i32) {
        match id {
            40 => self.en = !self.en,
            41 => {
                self.light = !self.light;
                self.theme(w);
            }
            80..=82 if self.settings && self.worker.is_none() => {
                self.timing = match id {
                    80 => Timing::Eco,
                    81 => Timing::Balanced,
                    _ => Timing::Ultra,
                };
                set(w, 13, "");
            }
            42 | 43 | 54 => {
                let options: Vec<&str> = match id {
                    42 => vec![
                        self.tr("چپ", "Left"),
                        self.tr("راست", "Right"),
                        self.tr("وسط", "Middle"),
                    ],
                    43 => vec![self.tr("یک بار", "Single"), self.tr("دوبار", "Double")],
                    _ => KEYS.iter().map(|v| v.0).collect(),
                };
                let mut rc = zeroed();
                GetWindowRect(GetDlgItem(w, id), &mut rc);
                let menu = CreatePopupMenu();
                for (i, s) in options.iter().enumerate() {
                    AppendMenuW(menu, MF_STRING, i + 1, wide(s).as_ptr());
                }
                let choice = TrackPopupMenu(menu, TPM_RETURNCMD, rc.left, rc.bottom, 0, w, null());
                DestroyMenu(menu);
                if choice > 0 {
                    match id {
                        42 => self.button = choice as usize - 1,
                        43 => self.double = choice == 2,
                        _ => {
                            self.key = choice as usize - 1;
                            self.register(w);
                        }
                    }
                }
            }
            70..=72 => {
                if self.worker.is_some() || self.picking {
                    return;
                }
                self.settings = id == 72;
                if !self.settings && (id == 71) != (self.mode == 2) {
                    if self.mode != 2 {
                        self.auto_mode = self.mode;
                    }
                    self.mode = if id == 71 { 2 } else { self.auto_mode };
                    for (control, stored) in
                        [20, 22, 23, 30].into_iter().zip(&mut self.other.inputs)
                    {
                        let current = get(w, control);
                        set(w, control, stored);
                        *stored = current;
                    }
                    std::mem::swap(&mut self.button, &mut self.other.button);
                    std::mem::swap(&mut self.double, &mut self.other.double);
                    std::mem::swap(&mut self.jitter, &mut self.other.jitter);
                    std::mem::swap(&mut self.scheduled, &mut self.other.scheduled);
                }
                set(w, 13, "");
            }
            61..=62 => self.mode = (62 - id) as usize,
            45 => {
                self.pick(w);
                return;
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
                set(w, 11, "ntp.time.ir");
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
        for h in [
            self.bg,
            self.strong,
            self.small,
            self.mono,
            self.font,
            self.heading,
        ] {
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
            WM_ERASEBKGND => return Some(1),
            WM_PAINT => a.paint(w, null_mut()),
            WM_PRINTCLIENT => a.paint(w, wp as _),
            WM_DRAWITEM if lp != 0 => a.button_paint(w, lp),
            WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT if a.bg != 0 => {
                return Some(a.edit_color(wp as _, lp as _))
            }
            WM_CLOSE if a.picking => {
                PostMessageW(a.overlay as HWND, WM_CLOSE, 0, 0);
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
        right: 792,
        bottom: 626,
    };
    AdjustWindowRect(&mut rect, style, 0);
    CreateWindowExW(
        0,
        class.as_ptr(),
        wide("AutoClicker Pro 2.0.4").as_ptr(),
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
            if APP.with(|a| a.borrow().picking) || IsDialogMessageW(w, &msg) == 0 {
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
            set(w, 30, "8, 9");
            SendMessageW(w, WM_COMMAND, 61, 0);
            SendMessageW(w, WM_COMMAND, 71, 0);
            assert_eq!(get(w, 30), "");
            // Exercise actual window messages without injecting desktop input.
            let open_picker = || {
                SendMessageW(w, WM_COMMAND, 45, 0);
                let popup = APP.with(|cell| cell.borrow().overlay as HWND);
                assert!(!popup.is_null());
                popup
            };
            for (x, y) in [(10i32, 20i32), (30, 40)] {
                let popup = open_picker();
                let mut pt = POINT { x, y };
                ScreenToClient(popup, &mut pt);
                let pos = (pt.x | (pt.y << 16)) as isize;
                SendMessageW(popup, WM_LBUTTONDOWN, 0, pos);
                SendMessageW(popup, WM_LBUTTONUP, 0, pos + 1);
                assert_eq!(IsWindow(popup), 0);
            }
            assert_eq!(get(w, 30), "10, 20\r\n30, 40");
            SendMessageW(open_picker(), WM_RBUTTONUP, 0, 0);
            SendMessageW(open_picker(), WM_KEYDOWN, VK_ESCAPE as usize, 0);
            assert_eq!(get(w, 30), "10, 20\r\n30, 40");
            set(w, 20, "120");
            APP.with(|cell| {
                let a = cell.borrow();
                let plan = a.plan(w, false).unwrap();
                assert_eq!(plan.points.len(), 2);
                assert!(!plan.repeat);
                assert!(a.scheduled);
            });
            assert_eq!(get(w, 45), "Add point");
            SendMessageW(w, WM_COMMAND, 72, 0);
            for (id, mode) in [
                (82, Timing::Ultra),
                (80, Timing::Eco),
                (81, Timing::Balanced),
            ] {
                SendMessageW(w, WM_COMMAND, id, 0);
                APP.with(|a| {
                    assert_eq!(a.borrow().plan(w, true).unwrap().timing, mode);
                    assert_eq!(a.borrow().plan(w, false).unwrap().timing, mode);
                });
            }
            SendMessageW(w, WM_HOTKEY, 1, 0);
            APP.with(|cell| assert!(cell.borrow().worker.is_none()));
            SendMessageW(w, WM_COMMAND, 70, 0);
            assert_eq!(get(w, 30), "8, 9");
            assert_eq!(get(w, 20), "100");
            APP.with(|cell| assert!(!cell.borrow().scheduled));
            SendMessageW(w, WM_COMMAND, 62, 0);
            assert_eq!(get(w, 45), "Pick point");
            SendMessageW(open_picker(), WM_KEYDOWN, VK_SPACE as usize, 0);
            assert_eq!(APP.with(|cell| cell.borrow().mode), 1);
            assert_eq!(parse_points(&get(w, 30)).unwrap().len(), 1);
            SendMessageW(w, WM_COMMAND, 41, 0);
            assert_eq!(get(w, 41), "Dark");
            SendMessageW(w, WM_COMMAND, 49, 0);
            SendMessageW(w, WM_COMMAND, 56, 0);
            assert_eq!(get(w, 55), "Stop");
            SendMessageW(w, WM_COMMAND, 55, 0);
            APP.with(|cell| assert!(cell.borrow().progress.stop.load(Relaxed)));
            SendMessageW(w, WM_APP + 2, 0, 0);
        }
    }
}
