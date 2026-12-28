//! Wi-Fi band/channel/RSSI helpers and lightweight TCP gateway latency measurement.

use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};

/// Converts Wi-Fi center frequency (kHz or MHz) to human-readable band string. Pure.
pub fn band_from_mhz(mhz: u32) -> Option<&'static str> {
    match mhz {
        2400..=2500 => Some("2.4 GHz"),
        5150..=5900 => Some("5 GHz"),
        5925..=7125 => Some("6 GHz"),
        _ => None,
    }
}

/// Estimates Windows 0..=100 link quality from RSSI in dBm. Pure.
pub fn rssi_to_percent(dbm: i32) -> u32 {
    if dbm <= -100 {
        0
    } else if dbm >= -50 {
        100
    } else {
        (2 * (dbm + 100)) as u32
    }
}

/// Estimates approximate RSSI in dBm from Windows 0..=100 link quality. Pure.
pub fn percent_to_rssi(pct: u32) -> i32 {
    let clamped = pct.min(100) as i32;
    (clamped / 2) - 100
}

/// Measures TCP connect latency in milliseconds to an explicit address (bounded timeout).
pub fn tcp_latency_ms(addr: SocketAddr, timeout: Duration) -> Option<u32> {
    let start = Instant::now();
    TcpStream::connect_timeout(&addr, timeout).ok()?;
    Some(start.elapsed().as_millis().min(u32::MAX as u128) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn band_and_rssi_conversions_are_accurate() {
        assert_eq!(band_from_mhz(2437), Some("2.4 GHz"));
        assert_eq!(band_from_mhz(5180), Some("5 GHz"));
        assert_eq!(band_from_mhz(6115), Some("6 GHz"));
        assert_eq!(band_from_mhz(900), None);
        assert_eq!(rssi_to_percent(-50), 100);
        assert_eq!(rssi_to_percent(-75), 50);
        assert_eq!(rssi_to_percent(-105), 0);
        assert_eq!(percent_to_rssi(100), -50);
        assert_eq!(percent_to_rssi(50), -75);
        assert_eq!(percent_to_rssi(0), -100);
    }
}
