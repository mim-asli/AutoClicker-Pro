// Exercise the production wait loop, never the input path.
include!("../src/engine.rs");

fn cpu() -> f64 {
    unsafe {
        let [mut start, mut end, mut kernel, mut user] = std::mem::zeroed();
        assert_ne!(
            GetProcessTimes(
                GetCurrentProcess(),
                &mut start,
                &mut end,
                &mut kernel,
                &mut user
            ),
            0
        );
        let ticks = |t: windows_sys::Win32::Foundation::FILETIME| {
            ((t.dwHighDateTime as u64) << 32) | t.dwLowDateTime as u64
        };
        (ticks(kernel) + ticks(user)) as f64 / 10_000_000.
    }
}

fn main() {
    let mut modes = [Timing::Eco, Timing::Balanced, Timing::Ultra];
    if std::env::args().any(|v| v == "reverse") {
        modes.reverse();
    }
    for mode in modes {
        let timer = Timer::new(mode);
        let p = Progress::default();
        for (ms, n) in [(1, 1000), (10, 200), (100, 40)] {
            let mut samples = Vec::with_capacity(n);
            let wall = Instant::now();
            let before = cpu();
            for _ in 0..n {
                let target = Instant::now() + Duration::from_millis(ms);
                timer.until(target, &p);
                samples.push(target.elapsed().as_secs_f64() * 1e6);
            }
            let pct = 100. * (cpu() - before) / wall.elapsed().as_secs_f64();
            samples.sort_by(f64::total_cmp);
            println!(
                "TIMING {mode:?} {ms}ms n={n} median={:.1}us p95={:.1}us cpu={pct:.1}%",
                samples[n / 2],
                samples[n * 95 / 100 - 1]
            );
        }
    }
}
