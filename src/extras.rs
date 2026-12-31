use super::*;
use eframe::egui::*;
use std::io;
use std::path::Path;

#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub struct Position {
    pub shares: u64,
    pub average: f64,
}
impl Position {
    pub fn valid(&self) -> bool {
        (1..=1_000_000_000_000).contains(&self.shares)
            && self.average.is_finite()
            && self.average > 0.
            && self.average <= 1_000_000.
    }
    pub fn values(&self, price: f64) -> (f64, f64) {
        (
            self.average * self.shares as f64,
            price * self.shares as f64,
        )
    }
}
fn decode(bytes: &[u8]) -> Option<Config> {
    let raw: serde_json::Value = serde_json::from_slice(bytes).ok()?;
    raw.get("stocks")?.as_array()?;
    serde_json::from_value(raw).ok()
}
pub fn load_settings(path: &Path) -> (Option<Config>, bool) {
    if let Some(c) = fs::read(path).ok().and_then(|b| decode(&b)) {
        return (Some(c), false);
    }
    let backup = path.with_extension("bak");
    (
        fs::read(&backup).ok().and_then(|b| decode(&b)),
        path.exists() || backup.exists(),
    )
}
pub fn save_settings(path: &Path, c: &Config) -> io::Result<()> {
    let data = serde_json::to_vec_pretty(c)?;
    let backup = path.with_extension("bak");
    match fs::read(path) {
        Ok(old) if decode(&old).is_some() => write(backup, &old)?,
        Ok(old) => write(path.with_extension(format!("corrupt-{}", now())), &old)?,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            if !backup.exists() {
                write(backup, &data)?;
            }
        }
        Err(e) => return Err(e),
    }
    write(path.to_owned(), &data)
}

fn merge(stocks: &mut Vec<Stock>, bytes: &[u8]) -> Result<usize, &'static str> {
    let mut entries: Vec<Stock> =
        serde_json::from_slice(bytes).map_err(|_| "Invalid watchlist JSON")?;
    let mut seen: std::collections::HashSet<_> = stocks.iter().map(|x| x.code.clone()).collect();
    for x in &mut entries {
        x.code = symbol(&x.code).ok_or("Invalid Bursa symbol")?;
        x.name = x.name.trim().to_string();
        x.normalize_ranhill();
        if x.name.is_empty() || x.name.chars().count() > 160 || x.name.chars().any(char::is_control)
        {
            return Err("Invalid stock name");
        }
    }
    entries.retain(|x| seen.insert(x.code.clone()));
    if entries.len() > 200 {
        return Err("Import up to 200 new stocks at once");
    }
    let count = entries.len();
    stocks.extend(entries);
    Ok(count)
}
pub fn transfer(ui: &mut Ui, s: &mut State, notice: &mut String) {
    ui.horizontal_wrapped(|ui| {
        if ui
            .button("Export watchlist")
            .on_hover_text("Saves stock names and codes beside BursaDeck.exe")
            .clicked()
        {
            let name = format!("watchlist-{}.json", now());
            *notice = match write(
                dir().join(&name),
                &serde_json::to_vec_pretty(&s.cfg.stocks).unwrap(),
            ) {
                Ok(()) => format!("Saved {name} beside BursaDeck.exe"),
                Err(_) => "Cannot write watchlist file".into(),
            }
        }
        if ui.button("Import watchlist.json").clicked() {
            let path = dir().join("watchlist.json");
            *notice = match fs::metadata(&path)
                .ok()
                .filter(|m| m.len() <= 1048576)
                .and_then(|_| fs::read(path).ok())
            {
                Some(data) => match merge(&mut s.cfg.stocks, &data) {
                    Ok(n) => {
                        if n > 0 && !s.paused {
                            s.force = true
                        }
                        format!("Added {n} stocks. Existing entries kept.")
                    }
                    Err(e) => e.into(),
                },
                None => "Place watchlist.json (up to 1 MB) beside BursaDeck.exe.".into(),
            }
        }
        ui.weak("Import merges codes from the app folder.");
    });
}
#[derive(Default)]
pub struct Editor {
    pub code: String,
    shares: String,
    cost: String,
    error: String,
}
impl Editor {
    pub fn show(&mut self, ui: &mut Ui, s: &mut State, code: &str) {
        if self.code != code {
            self.code = code.into();
            let p = s.cfg.positions.get(code);
            self.shares = p.map(|p| p.shares.to_string()).unwrap_or_default();
            self.cost = p.map(|p| p.average.to_string()).unwrap_or_default();
            self.error.clear();
        }
        ui.horizontal_wrapped(|ui| {
            ui.label("Shares");
            ui.add(TextEdit::singleline(&mut self.shares).desired_width(108.));
            ui.label("Average cost (RM)");
            ui.add(TextEdit::singleline(&mut self.cost).desired_width(100.));
            if ui.button("Save holding").clicked() {
                let p = Position {
                    shares: self.shares.trim().parse().unwrap_or_default(),
                    average: self.cost.trim().parse().unwrap_or_default(),
                };
                if p.valid() && s.cfg.stocks.iter().any(|x| x.code == code) {
                    s.cfg.positions.insert(code.into(), p);
                    self.error.clear();
                } else {
                    self.error =
                        "Select a stock and enter whole shares and a positive average cost.".into()
                }
            }
            if s.cfg.positions.contains_key(code) && ui.button("Clear holding").clicked() {
                s.cfg.positions.remove(code);
                *self = Self::default();
            }
        });
        if !self.error.is_empty() {
            ui.label(&self.error);
        }
        let mut cost = 0.;
        let mut value = 0.;
        let mut count = 0;
        let mut stale = 0;
        let mut lines = vec![];
        for (key, h) in &s.cfg.positions {
            let row = s.rows.get(key);
            let q = row.and_then(|r| r.q.as_deref());
            let mut vals = ["—".to_owned(), "—".into(), "—".into(), "No quote".into()];
            let mut change = 0.;
            if let Some(q) = q {
                let (a, b) = h.values(q.price);
                cost += a;
                value += b;
                count += 1;
                change = b - a;
                let status = if row.is_some_and(|r| !r.error.is_empty()) {
                    "Cached"
                } else if q.prior {
                    "Prior"
                } else {
                    ""
                };
                if !status.is_empty() {
                    stale += 1;
                }
                vals = [
                    format!("{:.3}", q.price),
                    format!("{b:.2}"),
                    format!("{change:+.2} ({:+.2}%)", 100. * change / a),
                    format!("{} {status}", myt(q.stamp).format("%d %b %y")),
                ];
            }
            lines.push((key, h, vals, change));
        }
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            if count > 0 {
                ui.strong(format!("Value   RM {value:.2}"));
                ui.label(format!("Cost   RM {cost:.2}"));
                ui.colored_label(
                    gui::tone(value - cost, s.cfg.light),
                    format!(
                        "Unrealized P/L   RM {:+.2} ({:+.2}%)",
                        value - cost,
                        (value - cost) / cost * 100.
                    ),
                );
            }
            ui.label(format!(
                "{count}/{} priced  ·  {stale} cached or prior",
                lines.len()
            ));
        });
        ui.weak(
            "Totals use priced holdings only. Prices may be delayed. Excludes dividends and fees.",
        );
        if lines.is_empty() {
            ui.label("Choose a watchlist stock above to record your first holding.");
        }
        ScrollArea::both().show(ui, |ui| {
            desk::overview(ui, s);
            ui.separator();
            Grid::new("holdings")
                .striped(true)
                .spacing([22., 12.])
                .show(ui, |ui| {
                    for label in [
                        "Stock",
                        "Shares",
                        "Avg RM",
                        "Last RM",
                        "Value RM",
                        "P/L RM",
                        "Quote date",
                    ] {
                        ui.strong(label);
                    }
                    ui.end_row();
                    for (key, h, v, change) in lines {
                        ui.label(key);
                        ui.label(h.shares.to_string());
                        ui.label(format!("{:.3}", h.average));
                        ui.label(&v[0]);
                        ui.label(&v[1]);
                        ui.colored_label(gui::tone(change, s.cfg.light), &v[2]);
                        ui.label(&v[3]);
                        ui.end_row();
                    }
                });
        });
    }
}

fn version(tag: &str) -> Option<[u32; 3]> {
    let mut parts = tag.trim_start_matches('v').split('.');
    let mut v = [0; 3];
    for n in &mut v {
        *n = parts.next()?.parse().ok()?;
    }
    parts.next().is_none().then_some(v)
}
fn newer(tag: &str, current: &str) -> Option<bool> {
    let latest = version(tag)?;
    let base = version(current.split('-').next()?)?;
    Some(latest > base || latest == base && current.contains('-'))
}
#[derive(Default)]
pub struct Updates {
    rx: Option<std::sync::mpsc::Receiver<Result<String, String>>>,
    status: String,
    available: bool,
}
impl Updates {
    pub fn check(&mut self, ctx: Context) {
        if self.rx.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        self.rx = Some(rx);
        self.status = "Checking GitHub…".into();
        self.available = false;
        std::thread::spawn(move || {
            #[cfg(windows)]
            let res = net::latest();
            #[cfg(not(windows))]
            let res = Err("Windows only".into());
            let _ = tx.send(res);
            ctx.request_repaint();
        });
    }
    pub fn banner(&mut self, ui: &mut Ui) {
        if let Some(Ok(result)) = self.rx.as_ref().map(|rx| rx.try_recv()) {
            self.rx = None;
            self.status = match result {
                Ok(tag) => match newer(&tag, env!("CARGO_PKG_VERSION")) {
                    Some(true) => {
                        self.available = true;
                        format!("BursaDeck {tag} available")
                    }
                    Some(false) => format!("Latest stable release is {tag}"),
                    None => "Invalid GitHub release tag".into(),
                },
                Err(e) => format!("Update check failed ({e})"),
            };
        }
        if self.available {
            ui.horizontal_wrapped(|ui| {
                ui.strong(&self.status);
                ui.hyperlink_to(
                    "View release",
                    "https://github.com/justeric-sudo/BursaDeck/releases/latest",
                );
                if ui.small_button("Dismiss").clicked() {
                    self.available = false;
                }
            });
        }
    }
    pub fn settings(&mut self, ui: &mut Ui, c: &mut Config) {
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut c.updates, "Check GitHub at startup");
            if ui
                .add_enabled(self.rx.is_none(), Button::new("Check for updates"))
                .clicked()
            {
                self.check(ui.ctx().clone());
            }
            ui.label(&self.status);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn migration_and_backup_recovery() {
        let folder = std::env::temp_dir().join(format!("rw-{}-{}", std::process::id(), now()));
        fs::create_dir(&folder).unwrap();
        let p = folder.join("settings.json");
        let old = br#"{"stocks":[{"code":"0245.KL","name":"Test"}],"seconds":45}"#;
        fs::write(&p, old).unwrap();
        let (c, failed) = load_settings(&p);
        assert!(!failed);
        let mut c = c.unwrap();
        assert!(c.positions.is_empty() && c.updates);
        c.seconds = 60;
        save_settings(&p, &c).unwrap();
        let (saved, restored) = load_settings(&p);
        assert!(!restored);
        assert_eq!(saved.unwrap().seconds, 60);
        assert_eq!(fs::read(p.with_extension("bak")).unwrap(), old);
        fs::write(&p, b"{").unwrap();
        let (previous, recovered) = load_settings(&p);
        assert!(recovered);
        let previous = previous.unwrap();
        assert_eq!(previous.seconds, 45);
        save_settings(&p, &previous).unwrap();
        assert_eq!(fs::read(p.with_extension("bak")).unwrap(), old);
        assert!(!load_settings(&p).1);
        fs::remove_file(&p).unwrap();
        assert!(load_settings(&p).1);
        fs::remove_dir_all(folder).unwrap();
    }
    #[test]
    fn returns_and_validity() {
        let mut p = Position {
            shares: 200,
            average: 2.25,
        };
        assert!(p.valid());
        assert_eq!(p.values(2.75), (450., 550.));
        assert_eq!(p.values(2.), (450., 400.));
        p.shares = 0;
        assert!(!p.valid());
        p.shares = 1;
        p.average = f64::NAN;
        assert!(!p.valid());
    }
    #[test]
    fn stock_transfer_is_atomic() {
        let mut stocks = vec![];
        let raw = br#"[{"code":"0245","name":"Test"},{"code":"0245.KL","name":"Duplicate"}]"#;
        assert_eq!(merge(&mut stocks, raw), Ok(1));
        assert_eq!(stocks[0].code, "0245.KL");
        assert_eq!(stocks[0].name, "Test");
        let exported = serde_json::to_vec(&stocks).unwrap();
        assert_eq!(merge(&mut stocks, &exported), Ok(0));
        assert!(merge(
            &mut stocks,
            br#"[{"code":"1155","name":"Maybank"},{"code":"../","name":"X"}]"#
        )
        .is_err());
        assert_eq!(stocks.len(), 1);
    }
    #[test]
    fn compare_releases() {
        assert_eq!(newer("v0.2.8", "0.3.0-beta.1"), Some(false));
        assert_eq!(newer("v0.3.0", "0.3.0-beta.1"), Some(true));
        assert_eq!(newer("v0.10.0", "0.9.9"), Some(true));
        assert_eq!(newer("v0.3.0", "0.3.0"), Some(false));
        assert_eq!(newer("unknown", "0.3.0"), None);
    }
    #[test]
    fn averages_use_full_windows() {
        let prices: Vec<_> = (1..=201).map(f64::from).collect();
        for w in chart::WINDOWS {
            assert_eq!(chart::sma(&prices, w - 2, w), None);
            assert_eq!(chart::sma(&prices, w - 1, w), Some((w + 1) as f64 / 2.));
            assert_eq!(
                chart::sma(&prices, 200, w),
                Some(201. - (w - 1) as f64 / 2.)
            );
        }
    }
}
