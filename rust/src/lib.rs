use std::net::{ToSocketAddrs, UdpSocket};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const DAY: i64 = 86_400_000_000;

pub fn parse_clock(s: &str) -> Option<i64> {
    let (clock, fraction) = s.split_once('.').unwrap_or((s, "0"));
    let mut parts = clock.split(':');
    let mut field = |max| {
        let v = parts.next()?;
        if v.len() != 2 || !v.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        v.parse::<i64>().ok().filter(|n| *n < max)
    };
    let (h, m, sec) = (field(24)?, field(60)?, field(60)?);
    if parts.next().is_some()
        || fraction.is_empty()
        || fraction.len() > 6
        || !fraction.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    Some(
        ((h * 60 + m) * 60 + sec) * 1_000_000
            + fraction.parse::<i64>().ok()? * 10i64.pow(6 - fraction.len() as u32),
    )
}

pub fn clock(us: i64) -> String {
    let t = us.rem_euclid(DAY);
    format!(
        "{:02}:{:02}:{:02}.{:06}",
        t / 3_600_000_000,
        t / 60_000_000 % 60,
        t / 1_000_000 % 60,
        t % 1_000_000
    )
}

pub fn delay(now: i64, target: i64, correction: i64, offset: i64) -> i64 {
    (target + offset - now - correction).rem_euclid(DAY)
}

pub fn micros() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_micros() as i64
}

fn stamp(t: i64) -> [u8; 8] {
    let sec = (t / 1_000_000 + 2_208_988_800) as u64;
    ((sec << 32) | (((t % 1_000_000) as u64) << 32) / 1_000_000).to_be_bytes()
}

fn decode(bytes: &[u8], near: i64) -> i64 {
    let raw = u64::from_be_bytes(bytes.try_into().unwrap());
    let sec = (raw >> 32) as i64 - 2_208_988_800;
    let era = (near / 1_000_000 - sec + (1 << 31)).div_euclid(1 << 32);
    (sec + (era << 32)) * 1_000_000 + (((raw as u32 as i64) * 1_000_000 + (1 << 31)) >> 32)
}

fn measure(p: &[u8], a: i64, d: i64) -> Option<(i64, i64)> {
    if p.len() < 48
        || p[0] >> 6 == 3
        || p[0] & 7 != 4
        || !(3..=4).contains(&((p[0] >> 3) & 7))
        || !(1..=15).contains(&p[1])
        || p[24..32] != stamp(a)
        || p[32..40] == [0; 8]
        || p[40..48] == [0; 8]
    {
        return None;
    }
    let b = decode(&p[32..40], a);
    let c = decode(&p[40..48], a);
    let rtt = d - a - (c - b);
    let delta = ((b - a) + (c - d)) / 2;
    if c < b || !(0..=2_000_000).contains(&rtt) || delta.abs() > 60_000_000 {
        return None;
    }
    Some((delta, rtt))
}

pub fn sample() -> Option<(i64, i64)> {
    let server = ("ntp.time.ir", 123)
        .to_socket_addrs()
        .ok()?
        .find(|ip| ip.is_ipv4())?;
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect(server).ok()?;
    socket.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    let mut request = [0; 48];
    request[0] = 0x23;
    let a = micros();
    request[40..].copy_from_slice(&stamp(a));
    socket.send(&request).ok()?;
    let mut reply = [0; 512];
    let n = socket.recv(&mut reply).ok()?;
    measure(&reply[..n], a, micros())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clock_input() {
        assert_eq!(parse_clock("09:00:00.001"), Some(32_400_001_000));
        assert_eq!(parse_clock("23:59:59.999999"), Some(DAY - 1));
        for s in [
            "24:00:00",
            "01:60:00",
            "12:00:60",
            "12:00:00.",
            "00:00:00.1234567",
        ] {
            assert_eq!(parse_clock(s), None);
        }
    }
    #[test]
    fn offset_sign_and_rollover() {
        assert_eq!(delay(DAY - 1000, 500, 100, -200), 1200);
        assert_eq!(delay(100, 1000, 0, 100), 1000);
        assert_eq!(clock(-1), "23:59:59.999999");
    }
    #[test]
    fn ntp_validation_and_era() {
        for a in [1_800_000_000_000_000, 2_200_000_000_000_000] {
            let mut p = [0; 48];
            p[0] = 0x24;
            p[1] = 2;
            p[24..32].copy_from_slice(&stamp(a));
            p[32..40].copy_from_slice(&stamp(a + 5000));
            p[40..48].copy_from_slice(&stamp(a + 6000));
            assert_eq!(measure(&p, a, a + 5000), Some((3000, 4000)));
            assert_eq!(measure(&p, a + 1, a + 5000), None);
            p[1] = 0;
            assert_eq!(measure(&p, a, a + 5000), None);
        }
    }
}
