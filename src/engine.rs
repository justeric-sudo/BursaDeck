use super::*;
pub fn symbol(s: &str) -> Option<String> {
    let u = s.trim().to_ascii_uppercase();
    let k = u.strip_suffix(".KL").unwrap_or(&u);
    ((1..=12).contains(&k.len())
        && k.bytes().all(|x| x.is_ascii_alphanumeric() || x == b'-')
        && k.as_bytes()[0].is_ascii_alphanumeric())
    .then(|| format!("{k}.KL"))
}
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Stock {
    pub code: String,
    pub name: String,
}
impl Stock {
    pub fn normalize_ranhill(&mut self) -> bool {
        if self.code == "5272.KL" && self.name != "RANHILL"
            && self.name.eq_ignore_ascii_case("RANHILL")
        {
            self.name.make_ascii_uppercase();
            return true;
        }
        false
    }
}
pub fn search_results(b: &[u8]) -> Result<Vec<Stock>, String> {
    let v: serde_json::Value = serde_json::from_slice(b).map_err(|_| "Invalid response")?;
    Ok(v["quotes"]
        .as_array()
        .ok_or("Search unavailable")?
        .iter()
        .filter_map(|q| {
            let code = q["symbol"].as_str()?;
            if !code.ends_with(".KL") {
                return None;
            }
            let mut stock = Stock {
                code: symbol(code)?,
                name: q["shortname"].as_str().unwrap_or(code).into(),
            };
            stock.normalize_ranhill();
            Some(stock)
        })
        .collect())
}
pub const RULES: [&str; 4] = ["Price ≥", "Price ≤", "Change % ≥", "Change % ≤"];
#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub struct Alert {
    pub code: String,
    pub kind: usize,
    pub target: f64,
    pub hit: bool,
}
impl Alert {
    pub fn matches(&self, q: &Quote) -> bool {
        if q.prior {
            return false;
        }
        let Some(v) = (if self.kind < 2 {
            Some(q.price)
        } else {
            q.pct()
        }) else {
            return false;
        };
        if self.kind % 2 == 0 {
            v >= self.target
        } else {
            v <= self.target
        }
    }
}
pub const HEAD: [&str; 15] = [
    "Price",
    "Change",
    "Change %",
    "1M trend",
    "Prev close",
    "Open",
    "High",
    "Low",
    "Volume",
    "1W",
    "1M",
    "52W high",
    "52W low",
    "Date",
    "Alerts",
];
#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub struct Column {
    pub id: usize,
    pub width: f32,
    pub visible: bool,
}
#[derive(Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Config {
    pub lists: crate::desk::Lists,
    pub history: Vec<String>,
    pub positions: std::collections::BTreeMap<String, crate::extras::Position>,
    pub averages: [bool; 3],
    pub updates: bool,
    pub stocks: Vec<Stock>,
    #[serde(default)]
    sunway_added: bool,
    pub alerts: Vec<Alert>,
    pub seconds: u64,
    pub light: bool,
    pub text_size: u8,
    pub row_spacing: u8,
    pub font: crate::typography::Typeface,
    pub chart: crate::chart::Mode,
    pub bold_text: bool,
    #[serde(rename = "style", default, skip_serializing)]
    legacy_style: u8,
    pub palette: usize,
    pub top: bool,
    pub cols: Vec<Column>,
    pub holidays: String,
    pub minimize: bool,
}
pub const INTERVALS: [u64; 10] = [15, 20, 25, 30, 35, 40, 45, 50, 55, 60];

fn refresh_interval(seconds: u64) -> u64 {
    INTERVALS.iter().copied().find(|&v| v >= seconds).unwrap_or(60)
}

impl Config {
    fn upgrade_theme(&mut self) -> bool {
        let changed = self.legacy_style != 0 || self.palette >= theme::NAMES.len();
        if self.legacy_style != 0 {
            self.light = true;
            self.legacy_style = 0;
        }
        if self.palette >= theme::NAMES.len() {
            self.palette = 0;
        }
        changed
    }

    fn upgrade_watchlist(&mut self) -> bool {
        let mut changed = false;
        for stock in &mut self.stocks {
            changed |= stock.normalize_ranhill();
        }
        if self.sunway_added {
            return changed;
        }
        if !self.stocks.iter().any(|s| s.code == "5211.KL") {
            self.stocks.push(Stock {
                code: "5211.KL".into(),
                name: "SUNWAY".into(),
            });
        }
        self.sunway_added = true;
        true
    }
}
impl Default for Config {
    fn default() -> Self {
        Self{
lists:Default::default(),history:vec![],positions:Default::default(),averages:[false;3],updates:true,sunway_added:true,stocks:LIST.iter().map(|&(s,n)|Stock{code:s.into(),name:n.into()}).collect(),
alerts:vec![],seconds:30,light:false,font:Default::default(),text_size:15,row_spacing:0,chart:crate::chart::Mode::Line,bold_text:false,legacy_style:0,palette:0,top:false,minimize:true,
cols:(0..HEAD.len()).map(|id|Column{id,width:if id==3||id==8{104.}else{86.},visible:!matches!(id,11|12)}).collect(),
holidays:"2026-12-25 2027-01-01 2027-01-22 2027-02-01 2027-02-08 2027-02-24 2027-03-10 2027-03-11 2027-05-17 2027-05-20 2027-06-07 2027-06-08 2027-08-16 2027-08-31 2027-09-16 2027-10-28".into()
}
    }
}
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
pub fn myt(s: u64) -> DateTime<Utc> {
    DateTime::from_timestamp(s.min(4102444800) as i64 + 28800, 0).unwrap()
}
pub fn market(t: DateTime<Utc>, c: &Config) -> &'static str {
    if t.weekday().number_from_monday() > 5
        || c.holidays
            .split_whitespace()
            .any(|s| s == t.date_naive().to_string())
    {
        return "Closed";
    }
    match t.hour() * 60 + t.minute() {
        510..=539 | 840..=869 => "Pre-open",
        540..=749 | 870..=1019 => "Open",
        750..=839 => "Lunch break",
        _ => "Closed",
    }
}
pub fn dir() -> PathBuf {
    std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .to_owned()
}
pub fn write(path: PathBuf, bytes: &[u8]) -> std::io::Result<()> {
    fs::create_dir_all(path.parent().unwrap())?;
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&tmp, bytes)?;
    fs::rename(tmp, path)
}
fn save_json(p: &str, v: &impl Serialize) -> bool {
    write(dir().join(p), &serde_json::to_vec_pretty(v).unwrap()).is_ok()
}
const SETTINGS: &str = "config/settings.json";
const CACHE: &str = "cache/prices.json";
#[derive(Default, Clone)]
pub struct Row {
    pub q: Option<Arc<Quote>>,
    pub error: String,
}
#[derive(Clone)]
pub struct State {
    pub cfg: Config,
    pub rows: HashMap<String, Row>,
    pub next: Instant,
    pub paused: bool,
    pub busy: bool,
    pub force: bool,
    pub limited: bool,
    pub message: String,
    pub disk: String,
    pub last: u64,
}
impl State {
    pub fn new() -> Self {
        Self {
            cfg: Config::default(),
            rows: HashMap::new(),
            next: Instant::now(),
            paused: false,
            busy: false,
            force: true,
            limited: false,
            message: String::new(),
            disk: String::new(),
            last: 0,
        }
    }
    pub fn load() -> Self {
        let mut s = Self::new();
        let path = dir().join(SETTINGS);
        let (loaded, recovery) = crate::extras::load_settings(&path);
        if let Some(mut c) = loaded {
            c.positions
                .retain(|code, p| p.valid() && c.stocks.iter().any(|x| x.code == *code));
            let theme_changed = c.upgrade_theme();
            if c.row_spacing > 3 { c.row_spacing = 0; }
            c.text_size = c.text_size.clamp(14, 18);
            let interval = refresh_interval(c.seconds);
            let migrated = c.seconds != interval;
            c.seconds = interval;
            c.alerts.retain(|a| a.kind < 4);
            c.cols.retain(|a| a.id < HEAD.len());
            c.stocks
                .retain(|a| symbol(&a.code).as_ref() == Some(&a.code));
            let updated = c.upgrade_watchlist();
            c.history.truncate(500);
            if c.lists.active > c.lists.tabs.len() { c.lists.active = 0; }
            s.cfg = c;
            if updated || recovery || migrated || theme_changed {
                s.save();
                if recovery && s.disk.is_empty() {
                    s.message = "Settings recovered from backup.".into();
                }
            }
        } else if recovery {
            s.disk =
                "Settings unreadable. Using defaults. The damaged file will be preserved on save."
                    .into();
        }
        if let Ok(b) = fs::read(dir().join(CACHE)) {
            if let Ok(v) = serde_json::from_slice::<HashMap<String, Quote>>(&b) {
                for (k, q) in v {
                    if q.history.len() == q.dates.len() && !q.history.is_empty() {
                        s.rows.insert(
                            k,
                            Row {
                                q: Some(Arc::new(q)),
                                error: "Cached".into(),
                            },
                        );
                    }
                }
            }
        }
        s
    }
    pub fn save(&mut self) {
        self.disk = if crate::extras::save_settings(&dir().join(SETTINGS), &self.cfg).is_ok() {
            String::new()
        } else {
            "Cannot save settings. Move the app to a writable folder.".into()
        }
    }
    pub fn accept(&mut self, code: &str, res: Result<Quote, String>) -> Vec<String> {
        let mut hits = vec![];
        let row = self.rows.entry(code.into()).or_default();
        match res {
            Err(e) => {
                self.limited |= e == "HTTP 429";
                row.error = e
            }
            Ok(q) => {
                row.error.clear();
                if myt(q.stamp).date_naive() == myt(now()).date_naive() {
                    for a in &mut self.cfg.alerts {
                        if a.code == code && !a.hit && a.matches(&q) {
                            a.hit = true;
                            hits.push(format!(
                                "{}   {} {}   •   RM {:.3}",
                                code, RULES[a.kind], a.target, q.price
                            ));
                        }
                    }
                }
                row.q = Some(Arc::new(q));
                self.last = now();
            }
        }
        for h in &hits {
            self.cfg.history.insert(0, format!("{} MYT   {h}", myt(now()).format("%d %b %Y %H:%M:%S")));
            self.cfg.history.truncate(500);
            self.message = h.clone()
        }
        #[cfg(not(test))]
        if !hits.is_empty() {
            self.save()
        }
        hits
    }
}
pub type Shared = Arc<Mutex<State>>;
#[cfg(windows)]
pub fn start(state: Shared, ctx: eframe::egui::Context) {
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(300));
        let codes = {
            let mut s = state.lock().unwrap();
            if s.limited && Instant::now() >= s.next {
                s.limited = false;
            }
            if s.limited || (!s.force && (s.next > Instant::now() || s.paused)) {
                continue;
            }
            s.busy = true;
            s.force = false;
            s.limited = false;
            s.cfg
                .stocks
                .iter()
                .map(|x| x.code.clone())
                .collect::<Vec<_>>()
        };
        let start = Instant::now();
        for (batch, chunk) in codes.chunks(3).enumerate() {
            let workers: Vec<_> = chunk
                .iter()
                .cloned()
                .map(|code| std::thread::spawn(move || net::fetch(&code)))
                .collect();
            for (code, w) in chunk.iter().zip(workers) {
                let result = w.join().unwrap_or_else(|_| Err("Fetch failed".into()));
                let mut s = state.lock().unwrap();
                if !s.cfg.stocks.iter().any(|x| x.code == *code) {
                    continue;
                }
                for h in s.accept(code, result) {
                    tray::notify(&h)
                }
                drop(s);
                ctx.request_repaint();
            }
            let mut status = state.lock().unwrap();
            if status.limited {
                for code in codes.iter().skip((batch + 1) * 3) {
                    status.rows.entry(code.clone()).or_default().error = "Rate limit".into();
                }
                break;
            }
        }
        let mut s = state.lock().unwrap();
        let quotes: HashMap<_, _> = s
            .rows
            .iter()
            .filter_map(|(k, r)| Some((k, r.q.as_deref()?)))
            .collect();
        if !save_json(CACHE, &quotes) {
            s.disk = "Unable to save quote cache".into()
        }
        let secs = refresh_interval(s.cfg.seconds);
        s.next = if s.limited {
            Instant::now() + Duration::from_secs(120)
        } else {
            (start + Duration::from_secs(secs)).max(Instant::now() + Duration::from_secs(1))
        };
        s.busy = false;
        drop(s);
        ctx.request_repaint();
    });
}

#[cfg(test)]
mod upgrades {
    use super::*;
    #[test]
    fn legacy_themes_keep_color_and_interval() {
        for style in [1, 2] {
            let mut cfg: Config = serde_json::from_value(serde_json::json!({
                "style": style, "palette": 4, "light": false, "seconds": 45
            })).unwrap();
            assert!(cfg.upgrade_theme());
            assert!(cfg.light);
            assert_eq!((cfg.palette, cfg.seconds), (4, 45));
            assert!(!cfg.upgrade_theme());
            assert!(serde_json::to_value(&cfg).unwrap().get("style").is_none());
        }
    }

    #[test]
    fn interval_bounds_and_migration() {
        assert_eq!(Config::default().seconds, 30);
        for seconds in INTERVALS {
            assert_eq!(refresh_interval(seconds), seconds);
        }
        assert_eq!(refresh_interval(0), 15);
        assert_eq!(refresh_interval(16), 20);
        assert_eq!(refresh_interval(3600), 60);
        let old: Config = serde_json::from_str(r#"{"slow":true,"seconds":45}"#).unwrap();
        assert_eq!(refresh_interval(old.seconds), 45);
    }

    #[test]
    fn add_once_allow_removal() {
        let mut cfg: Config =
            serde_json::from_str(r#"{"stocks":[{"code":"1155.KL","name":"Custom"}],"seconds":45}"#)
                .unwrap();
        assert!(cfg.upgrade_watchlist());
        assert_eq!(cfg.stocks.len(), 2);
        assert_eq!(cfg.stocks[0].name, "Custom");
        assert_eq!(cfg.stocks[1].code, "5211.KL");
        assert_eq!(cfg.seconds, 45);
        cfg.stocks.pop();
        let mut saved: Config = serde_json::from_slice(&serde_json::to_vec(&cfg).unwrap()).unwrap();
        assert!(!saved.upgrade_watchlist());
        assert_eq!(saved.stocks.len(), 1);
    }
    #[test]
    fn ranhill_label_migrates_once() {
        let mut cfg = Config::default();
        let i = cfg.stocks.iter().position(|s| s.code == "5272.KL").unwrap();
        assert_eq!(cfg.stocks[i].name, "RANHILL");
        cfg.stocks[i].name = "Ranhill".into();
        assert!(cfg.upgrade_watchlist());
        assert_eq!(cfg.stocks[i].name, "RANHILL");
        assert!(!cfg.upgrade_watchlist());
        cfg.stocks[i].name = "My Ranhill".into();
        assert!(!cfg.upgrade_watchlist());
        assert_eq!(cfg.stocks[i].name, "My Ranhill");
    }
    #[test]
    fn preserve_existing() {
        let mut cfg: Config =
            serde_json::from_str(r#"{"stocks":[{"code":"5211.KL","name":"Sunway custom"}]}"#)
                .unwrap();
        cfg.upgrade_watchlist();
        assert_eq!(cfg.stocks.len(), 1);
        assert_eq!(cfg.stocks[0].name, "Sunway custom");
        assert_eq!(
            Config::default()
                .stocks
                .iter()
                .filter(|x| x.code == "5211.KL")
                .count(),
            1
        );
    }
}
