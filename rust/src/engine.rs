use autoclicker_pro::micros;
use std::{
    fs::{File, OpenOptions},
    io::{BufWriter, Write},
    mem::size_of,
    ptr::null,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
        Arc,
    },
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0},
    System::Threading::*,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

pub type Point = (i32, i32);
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Timing {
    Eco,
    #[default]
    Balanced,
    Ultra,
}

impl Timing {
    fn spin_budget(self) -> Duration {
        Duration::from_micros(match self {
            Self::Eco => 0,
            Self::Balanced => 500,
            Self::Ultra => 3000,
        })
    }
}

pub struct Plan {
    pub timing: Timing,
    pub points: Vec<Option<Point>>,
    pub repeat: bool,
    pub wait: Duration,
    pub interval: Duration,
    pub limit: Option<Duration>,
    pub button: usize,
    pub double: bool,
    pub jitter: bool,
    pub dry: bool,
    pub log: bool,
}

#[derive(Default)]
pub struct Progress {
    pub stop: AtomicBool,
    pub count: AtomicU64,
    pub late: AtomicU64,
    pub active: AtomicBool,
}

struct Timer(HANDLE, Duration);
impl Timer {
    fn new(mode: Timing) -> Self {
        unsafe {
            Self(
                CreateWaitableTimerExW(null(), null(), 2, TIMER_ALL_ACCESS),
                mode.spin_budget(),
            )
        }
    }

    fn until(&self, target: Instant, p: &Progress) -> bool {
        while !p.stop.load(Relaxed) {
            let left = target.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return true;
            }
            if left <= self.1 {
                std::hint::spin_loop();
                continue;
            }
            // Bound cancellation latency and leave the final interval for active waiting.
            let part = (left - self.1).min(Duration::from_millis(15));
            let due = -(part.as_nanos() as i64 / 100).max(1);
            unsafe {
                if !self.0.is_null()
                    && SetWaitableTimer(self.0, &due, 0, None, null(), 0) != 0
                    && WaitForSingleObject(self.0, 50) == WAIT_OBJECT_0
                {
                    continue;
                }
            }
            std::thread::sleep(part);
        }
        false
    }
}
impl Drop for Timer {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}

fn mouse(flags: u32) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: 0,
                dy: 0,
                mouseData: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn send(point: Option<Point>, button: usize, double: bool, p: &Progress) -> Result<u32, String> {
    let (down, up) = [
        (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP),
        (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP),
        (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP),
    ][button];
    let events = [mouse(down), mouse(up), mouse(down), mouse(up)];
    let n = if double { 4 } else { 2 };
    unsafe {
        if let Some((x, y)) = point {
            let mut pos = std::mem::zeroed();
            if SetPhysicalCursorPos(x, y) == 0
                || GetPhysicalCursorPos(&mut pos) == 0
                || pos.x != x
                || pos.y != y
            {
                return Err(format!("Cursor ({x}, {y})"));
            }
        }
        if p.stop.load(Relaxed) {
            return Ok(0);
        }
        let size = size_of::<INPUT>() as i32;
        let sent = SendInput(n, events.as_ptr(), size);
        if sent != n {
            if sent % 2 != 0 {
                SendInput(1, &events[1], size);
            }
            p.count.fetch_add((sent / 2) as u64, Relaxed);
            return Err(format!("SendInput {sent}/{n}"));
        }
        Ok(sent / 2)
    }
}

fn logfile() -> Result<BufWriter<File>, String> {
    let mut path =
        std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA")?);
    path.push("AutoClickerPro");
    std::fs::create_dir_all(&path).map_err(|e| e.to_string())?;
    path.push(format!("clicks-{}.csv", micros()));
    let file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)
        .map_err(|e| e.to_string())?;
    let mut out = BufWriter::new(file);
    writeln!(out, "dispatch_unix_us,return_unix_us,late_us,clicks").map_err(|e| e.to_string())?;
    Ok(out)
}

pub fn run(plan: Plan, progress: Arc<Progress>, start: Instant) -> Result<String, String> {
    let p = &*progress;
    let timer = Timer::new(plan.timing);
    let mut log = if plan.log && !plan.dry {
        Some(logfile()?)
    } else {
        None
    };
    let mut deadline = start + plan.wait;
    let mut rng = micros() as u64;
    let mut index = 0;
    let mut worst = 0;
    let mut total = 0u128;
    let mut first = None;
    let mut end = None;
    while timer.until(end.map_or(deadline, |t: Instant| t.min(deadline)), p) {
        let now = Instant::now();
        if end.is_some_and(|t| now >= t) {
            break;
        }
        if first.is_none() {
            first = Some(now);
            end = plan.limit.map(|d| now + d);
            p.active.store(true, Relaxed);
        }
        let late = now.saturating_duration_since(deadline).as_micros() as u64;
        let before = if log.is_some() { micros() } else { 0 };
        let count = if plan.dry {
            1
        } else {
            send(
                plan.points[if plan.repeat { 0 } else { index }],
                plan.button,
                plan.double,
                p,
            )?
        };
        if count == 0 {
            break;
        }
        p.count.fetch_add(count as u64, Relaxed);
        if let Some(file) = &mut log {
            writeln!(file, "{before},{},{late},{count}", micros()).map_err(|e| e.to_string())?;
        }
        p.late.store(late, Relaxed);
        // Thread creation and setup precede the first tick. Only measure actual waits.
        if plan.dry && index > 0 {
            worst = worst.max(late);
            total += late as u128;
        }
        index += 1;
        if !plan.repeat && index == plan.points.len() {
            break;
        }
        if plan.jitter {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
        }
        let delta = if plan.jitter {
            (rng % 20001) as i64 - 10000
        } else {
            0
        };
        let gap = (plan.interval.as_micros() as i64 + delta).max(100);
        deadline = now + Duration::from_micros(gap as u64);
    }
    if let Some(mut file) = log {
        file.flush().map_err(|e| e.to_string())?;
    }
    if plan.dry && index == 1 {
        return Ok("TEST  •  Interval ≥ test duration".into());
    }
    if plan.dry && index > 1 {
        let elapsed = first.unwrap().elapsed().as_secs_f64();
        return Ok(format!(
            "TEST  •  {:.1} Hz    avg {} µs    max {} µs",
            index as f64 / elapsed,
            total / (index - 1) as u128,
            worst
        ));
    }
    Ok(String::new())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn demo() -> Plan {
        Plan {
            timing: Timing::Balanced,
            points: vec![None],
            repeat: true,
            wait: Duration::ZERO,
            interval: Duration::from_millis(2),
            limit: Some(Duration::from_millis(40)),
            button: 0,
            double: false,
            jitter: false,
            dry: true,
            log: false,
        }
    }
    #[test]
    fn all_modes_respect_deadlines_and_stop() {
        for mode in [Timing::Eco, Timing::Balanced, Timing::Ultra] {
            let timer = Timer::new(mode);
            let p = Progress::default();
            let target = Instant::now() + Duration::from_millis(5);
            assert!(timer.until(target, &p));
            assert!(Instant::now() >= target);
            p.stop.store(true, Relaxed);
            assert!(!timer.until(Instant::now() + Duration::from_secs(1), &p));
        }
    }
    #[test]
    fn dry_run_stops() {
        let p = Arc::new(Progress::default());
        let report = run(demo(), p.clone(), Instant::now()).unwrap();
        assert!(report.contains("Hz"));
        assert!(p.count.load(Relaxed) > 0);
    }
    #[test]
    fn cancellation_prevents_first_event() {
        let p = Arc::new(Progress::default());
        p.stop.store(true, Relaxed);
        run(demo(), p.clone(), Instant::now()).unwrap();
        assert_eq!(p.count.load(Relaxed), 0);
    }
}
