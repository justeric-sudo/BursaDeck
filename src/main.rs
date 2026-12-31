#![cfg_attr(windows, windows_subsystem = "windows")]
use chrono::{DateTime, Datelike, Timelike, Utc};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
mod chart;
mod desk;
mod diagnostics;
mod engine;
mod extras;
mod gui;
#[cfg(windows)]
mod net;
#[cfg(any(windows, test))]
mod restore;
mod theme;
#[cfg(windows)]
mod tray;
mod typography;
use engine::*;
#[cfg(windows)]
fn main() {
    if let Err(e) = gui::run() {
        use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR};
        let stage = match e {
            eframe::Error::Glutin(_)
            | eframe::Error::NoGlutinConfigs(..)
            | eframe::Error::OpenGL(_) => "graphics initialization",
            eframe::Error::Winit(_) | eframe::Error::WinitEventLoop(_) => "Windows window creation",
            _ => "app setup",
        };
        let text=format!("BursaDeck {} could not start. Failure during {stage}. Windows build {}.\nShare this message for troubleshooting.\0",env!("CARGO_PKG_VERSION"),diagnostics::build());
        unsafe {
            MessageBoxW(
                0,
                text.encode_utf16().collect::<Vec<_>>().as_ptr(),
                "BursaDeck startup\0"
                    .encode_utf16()
                    .collect::<Vec<_>>()
                    .as_ptr(),
                MB_ICONERROR,
            );
        }
    }
}
#[cfg(all(not(windows), not(test)))]
fn main() {}
const LIST: [(&str, &str); 12] = [
    ("8869.KL", "PMETAL"),
    ("7172.KL", "PMBTECH"),
    ("7195.KL", "BNASTRA"),
    ("0245.KL", "MNHLDG"),
    ("5296.KL", "MRDIY"),
    ("5272.KL", "RANHILL"),
    ("5337.KL", "ECOSHOP"),
    ("5347.KL", "TENAGA"),
    ("5183.KL", "PCHEM"),
    ("3034.KL", "HAPSENG"),
    ("4677.KL", "YTL"),
    ("5211.KL", "SUNWAY"),
];
#[derive(Debug, Serialize, Deserialize, Clone)]
struct Quote {
    price: f64,
    prev: Option<f64>,
    open: Option<f64>,
    week: Option<f64>,
    month: Option<f64>,
    history: Vec<f64>,
    #[serde(default)]
    candles: Vec<Option<[f64; 3]>>,
    dates: Vec<u64>,
    high: Option<f64>,
    low: Option<f64>,
    volume: Option<u64>,
    year_high: Option<f64>,
    year_low: Option<f64>,
    stamp: u64,
    prior: bool,
}
impl Quote {
    fn delta(&self) -> Option<f64> {
        Some((1000. * (self.price - self.prev?)).round() / 1000.)
    }
    fn pct(&self) -> Option<f64> {
        Some(self.delta()? * 100. / self.prev?)
    }
}
fn parse(bytes: &[u8], sym: &str) -> Option<Quote> {
    let root: serde_json::Value = serde_json::from_slice(bytes).ok()?;
    let r = &root["chart"]["result"][0];
    let meta = &r["meta"];
    if meta["symbol"] != sym || meta["currency"] != "MYR" {
        return None;
    }
    let q = &r["indicators"]["quote"][0];
    let closes = q["close"].as_array()?;
    let stamps = r["timestamp"].as_array()?;
    if stamps.len() != closes.len() {
        return None;
    }
    let val = |v: &serde_json::Value| {
        v.as_f64()
            .filter(|x| *x > 0.)
            .map(|x| (x * 1000.).round() / 1000.)
            .filter(|x| *x > 0. && *x < 1e7)
    };
    let i = closes.iter().rposition(|v| val(v).is_some())?;
    let ago = |n| val(closes.get(i.checked_sub(n)?)?);
    let prev = ago(1);
    let day = stamps[i].as_u64()?;
    let stamp = meta["regularMarketTime"]
        .as_u64()
        .filter(|t| (t + 28800) / 86400 == (day + 28800) / 86400)
        .unwrap_or(day);
    Some(Quote {
        price: ago(0)?,
        prev,
        open: val(&q["open"][i]).or(prev),
        week: ago(5),
        month: ago(21),
        high: val(&q["high"][i]),
        low: val(&q["low"][i]),
        volume: q["volume"][i].as_u64(),
        year_high: val(&meta["fiftyTwoWeekHigh"]),
        year_low: val(&meta["fiftyTwoWeekLow"]),
        dates: (0..=i)
            .filter(|&k| val(&closes[k]).is_some())
            .map(|k| stamps[k].as_u64().unwrap_or(0))
            .collect(),
        candles: (0..=i)
            .filter_map(|k| {
                let close = val(&closes[k])?;
                let candle = (|| {
                    let o = val(&q["open"][k])?;
                    let h = val(&q["high"][k])?;
                    let l = val(&q["low"][k])?;
                    (l <= o.min(close) && h >= o.max(close)).then_some([o, h, l])
                })();
                Some(candle)
            })
            .collect(),
        history: closes.iter().take(i + 1).filter_map(val).collect(),
        stamp,
        prior: i + 1 < closes.len(),
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    fn data(c: Vec<Option<f64>>) -> Vec<u8> {
        serde_json::to_vec(&serde_json::json!({"chart":{"result":[{"meta":{"symbol":"A","currency":"MYR"},"timestamp":vec![100;c.len()],"indicators":{"quote":[{"close":c,"open":[null]}]}}]}})).unwrap()
    }
    #[test]
    fn sessions() {
        let q = parse(&data((1..=22).map(|n| Some(n as f64)).collect()), "A").unwrap();
        assert_eq!(
            (q.open, q.week, q.month, q.delta()),
            (Some(21.), Some(17.), Some(1.), Some(1.))
        );
        assert_eq!(q.history.len(), 22);
        assert_eq!(q.stamp, 100)
    }
    #[test]
    fn missing() {
        let q = parse(&data(vec![Some(0.), Some(1.)]), "A").unwrap();
        assert!(q.pct().is_none() && q.week.is_none() && q.month.is_none());
        assert!(parse(&data(vec![Some(1.), None]), "A").unwrap().prior);
    }
    #[test]
    fn precision() {
        let q = parse(&data(vec![Some(1.), Some(0.995000005)]), "A").unwrap();
        assert_eq!(q.pct(), Some(-0.5));
    }
    #[test]
    fn rejects() {
        assert!(parse(b"429", "A").is_none());
        assert!(parse(&data(vec![Some(1.)]), "B").is_none());
        assert!(parse(&data(vec![]), "A").is_none())
    }
    #[test]
    #[ignore]
    fn downloaded() {
        for (s, _) in LIST {
            let q = parse(
                &std::fs::read(std::path::Path::new(&std::env::var("QUOTES").unwrap()).join(s))
                    .unwrap(),
                s,
            )
            .expect(s);
            println!("{s} {q:?}");
            assert!(q.pct().is_some() && q.month.is_some());
        }
    }
}
