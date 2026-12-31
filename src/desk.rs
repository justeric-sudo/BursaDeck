use super::*;
use eframe::egui::*;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[derive(Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Lists {
    pub tabs: Vec<Tab>,
    pub active: usize,
    pub sectors: BTreeMap<String, String>,
    pub grouped: bool,
}
#[derive(Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Tab {
    name: String,
    codes: BTreeSet<String>,
}
impl Lists {
    pub fn includes(&self, code: &str) -> bool {
        self.active.checked_sub(1).and_then(|i| self.tabs.get(i))
            .is_none_or(|tab| tab.codes.contains(code))
    }
    pub fn sector(&self, code: &str) -> &str {
        self.sectors.get(code).map(String::as_str).unwrap_or("Unassigned")
    }
    pub fn replace(&mut self, old: &str, new: Option<&str>) {
        self.sectors.remove(old);
        for tab in &mut self.tabs {
            if tab.codes.remove(old) {
                if let Some(code) = new { tab.codes.insert(code.into()); }
            }
        }
    }
    pub fn add_active(&mut self, code: &str) {
        if let Some(t) = self.active.checked_sub(1).and_then(|i| self.tabs.get_mut(i)) {
            t.codes.insert(code.into());
        }
    }
    pub fn cycle(&mut self, backwards: bool) {
        let n = self.tabs.len() + 1;
        self.active = (self.active + if backwards { n-1 } else { 1 }) % n;
    }
    pub fn bar(&mut self, ui: &mut Ui) {
        if self.tabs.is_empty() { return; }
        ScrollArea::horizontal().id_salt("list_tabs").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.active, 0, "All stocks");
                for (i, t) in self.tabs.iter().enumerate() {
                    ui.selectable_value(&mut self.active, i+1, format!("{}  {}", t.name, t.codes.len()));
                }
            });
        });
    }
    pub fn membership(&mut self, ui: &mut Ui, code: &str) {
        ui.push_id(("membership",code), |ui| {
            if let Some(t) = self.active.checked_sub(1).and_then(|i| self.tabs.get_mut(i)) {
                let mut checked = t.codes.contains(code);
                if ui.checkbox(&mut checked, "In tab").on_hover_text(&t.name).changed() {
                    if checked { t.codes.insert(code.to_owned()); } else { t.codes.remove(code); }
                }
            }
            ComboBox::from_id_salt("sector").selected_text(self.sector(code)).width(142.)
                .show_ui(ui, |ui| {
                    for label in SECTORS {
                        if ui.selectable_label(self.sector(code) == label, label).clicked() {
                            if label == "Unassigned" { self.sectors.remove(code); }
                            else { self.sectors.insert(code.into(), label.into()); }
                        }
                    }
                });
        });
    }
}
const SECTORS: [&str; 16] = ["Unassigned","Construction","Consumer","Energy","Finance","Health care","Industrial","Plantation","Property","REIT","Technology","Telecom","Transport","Utilities","Materials","Other"];

#[derive(Default)]
pub struct Manager {
    name: String,
    delete: Option<usize>,
    pub backup: BackupUi,
}
impl Manager {
    pub fn manage(&mut self, ui: &mut Ui, lists: &mut Lists) {
        let before = lists.active;
        lists.bar(ui);
        if before != lists.active { self.delete = None; self.name.clear(); }
        ui.horizontal_wrapped(|ui| {
            ui.add(TextEdit::singleline(&mut self.name).hint_text("Watchlist name").desired_width(164.).char_limit(28));
            let name = self.name.trim().to_string();
            let valid = !name.is_empty() && !name.eq_ignore_ascii_case("All stocks")
                && !lists.tabs.iter().any(|t| t.name.eq_ignore_ascii_case(&name));
            if ui.add_enabled(valid && lists.tabs.len()<20, Button::new("New tab")).clicked() {
                lists.tabs.push(Tab { name: name.clone(), ..Default::default() });
                lists.active = lists.tabs.len();
                self.name.clear();
                self.delete = None;
            }
            if lists.active > 0 {
                let idx = lists.active - 1;
                if ui.add_enabled(valid, Button::new("Rename")).clicked() {
                    lists.tabs[idx].name = name;
                    self.name.clear();
                }
                if self.delete == Some(idx) {
                    if ui.button("Delete tab only").clicked() {
                        lists.tabs.remove(idx);
                        lists.active = 0;
                        self.delete = None;
                    }
                    if ui.button("Cancel").clicked() { self.delete = None; }
                } else if ui.button("Delete tab").clicked() { self.delete = Some(idx); }
            }
        });
        ui.weak("Select a tab, then tick In tab below. Assign sectors beside each stock. Remove deletes a stock from all tabs.");
    }
}

// A portable snapshot never includes cached prices or machine-specific window geometry.
#[derive(Serialize, Deserialize)]
struct Snapshot {
    format: String,
    settings: Config,
}
fn validate(c: &Config) -> Result<(), &'static str> {
    let codes: BTreeSet<_> = c.stocks.iter().map(|s| s.code.as_str()).collect();
    let ids: BTreeSet<_> = c.cols.iter().map(|x| x.id).collect();
    if codes.len() != c.stocks.len() || c.stocks.iter().any(|s| symbol(&s.code).as_deref()!=Some(s.code.as_str())
        || s.name.trim().is_empty() || s.name.chars().any(char::is_control))
        || c.positions.iter().any(|(k,h)| !codes.contains(k.as_str()) || !h.valid())
        || c.alerts.iter().any(|a| !codes.contains(a.code.as_str()) || a.kind>=RULES.len() || !a.target.is_finite())
        || c.cols.len()!=ids.len() || c.cols.iter().any(|x| x.id>=HEAD.len() || !(70.0..=220.).contains(&x.width))
        || !INTERVALS.contains(&c.seconds) || !(14..=18).contains(&c.text_size) || c.row_spacing>3
        || c.palette>=theme::NAMES.len() || c.lists.active>c.lists.tabs.len() || c.lists.tabs.len()>20
        || c.lists.tabs.iter().any(|t| t.name.trim().is_empty() || t.name.chars().count()>28 || t.codes.iter().any(|k| !codes.contains(k.as_str())))
        || c.lists.sectors.iter().any(|(k,v)| !codes.contains(k.as_str()) || !SECTORS.contains(&v.as_str()))
        || c.history.len()>500 {
        return Err("Invalid backup data. No changes made.");
    }
    Ok(())
}
fn decode(data: &[u8]) -> Result<Config, &'static str> {
    let value: serde_json::Value = serde_json::from_slice(data).map_err(|_| "Unreadable backup")?;
    let settings = &value["settings"];
    let template = serde_json::to_value(Config::default()).unwrap();
    if template.as_object().unwrap().keys().any(|key| settings.get(key).is_none()) {
        return Err("Incomplete backup");
    }
    let snapshot: Snapshot = serde_json::from_value(value).map_err(|_| "Invalid backup")?;
    if snapshot.format != "BursaDeck-1" { return Err("Unsupported backup version"); }
    validate(&snapshot.settings)?;
    Ok(snapshot.settings)
}
fn save_copy(folder: &Path, cfg: &Config, prefix: &str) -> Result<String, &'static str> {
    use std::io::Write;
    let bytes = serde_json::to_vec_pretty(&Snapshot { format: "BursaDeck-1".into(), settings: cfg.clone() })
        .map_err(|_| "Cannot encode backup")?;
    decode(&bytes)?;
    let stamp = myt(now()).format("%Y%m%d-%H%M%S").to_string();
    fs::create_dir_all(folder).map_err(|_| "Cannot create backup folder")?;
    for n in 0..100 {
        let name = format!("BursaDeck-{stamp}-{prefix}-{n:02}.json");
        let path = folder.join(&name);
        let mut file = match fs::File::create_new(&path) {
            Ok(f) => f,
            Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists => continue,
            Err(_) => return Err("Cannot create backup"),
        };
        if file.write_all(&bytes).and_then(|_|file.sync_all()).is_err() {
            drop(file);
            let _ = fs::remove_file(path);
            return Err("Backup write failed");
        }
        return Ok(name);
    }
    Err("Try again in a second")
}

#[derive(Default)]
pub struct BackupUi {
    files: Vec<String>,
    preview: Option<Config>,
    status: String,
}
impl BackupUi {
    pub fn show(&mut self, ui: &mut Ui, c: &mut Config) -> bool {
        let mut restored = false;
        ui.collapsing("Backup and restore", |ui| {
            let folder = dir().join("backups");
            ui.label("Private JSON files in backups beside the app include settings, stocks, tabs, holdings and alerts. Copy them to the same folder on another PC to restore.");
            ui.horizontal_wrapped(|ui| {
                if ui.button("Create backup").clicked() {
                    self.status = match save_copy(&folder, c, "manual") {
                        Ok(name)=>format!("Saved {name}"), Err(e)=>e.into(),
                    };
                }
                if ui.button("Find backups").clicked() {
                    self.preview = None;
                    self.files = fs::read_dir(&folder).into_iter().flatten().flatten()
                        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
                        .filter_map(|e| e.file_name().into_string().ok())
                        .filter(|n| n.starts_with("BursaDeck-") && n.ends_with(".json")).collect();
                    self.files.sort_unstable_by(|a,b| b.cmp(a));
                    self.status = format!("{} backups found", self.files.len());
                }
                if !self.files.is_empty() {
                    ComboBox::from_id_salt("snapshots").selected_text("Preview a backup").show_ui(ui, |ui| {
                        for file in &self.files {
                            if ui.selectable_label(false, file).clicked() {
                                self.preview = None;
                                match fs::read(folder.join(file)).map_err(|_| "Cannot read backup").and_then(|b| decode(&b)) {
                                    Ok(cfg) => { self.status = file.clone(); self.preview = Some(cfg); }
                                    Err(e) => self.status = e.into(),
                                }
                            }
                        }
                    });
                }
            });
            ui.label(&self.status);
            if let Some(candidate) = &self.preview {
                ui.strong(format!("Replace current data with {} stocks, {} tabs, {} holdings and {} alerts? A safety copy is saved first.",
                    candidate.stocks.len(),candidate.lists.tabs.len(),candidate.positions.len(),candidate.alerts.len()));
                if ui.button("Confirm restore").clicked() {
                    match save_copy(&folder, c, "before-restore") {
                        Ok(name) => {
                            *c = candidate.clone();
                            self.status = format!("Restored. Safety copy saved as {name}");
                            restored = true;
                        }
                        Err(e) => self.status = e.into(),
                    }
                }
                if restored || ui.button("Cancel restore").clicked() { self.preview = None; }
            }
        });
        restored
    }
}

fn daily(s: &State) -> Option<(chrono::NaiveDate, f64, usize)> {
    let mut day = None;
    let mut change = 0.;
    let mut count = 0;
    for (code, holding) in &s.cfg.positions {
        let Some(row) = s.rows.get(code) else { continue };
        let Some(q) = row.q.as_ref() else { continue };
        if !row.error.is_empty() || q.prior { continue; }
        let date = myt(q.stamp).date_naive();
        if day.is_none_or(|old| date > old) {
            day = Some(date);
            count = 0;
            change = 0.;
        }
        if day == Some(date) {
            if let Some(delta) = q.delta() {
                change += delta * holding.shares as f64;
                count += 1;
            }
        }
    }
    day.filter(|_| count > 0).map(|d| (d, change, count))
}

fn allocation(s: &State) -> Vec<(String,f64)> {
    let mut data: Vec<_> = s.cfg.positions.iter().filter_map(|(code,p)| {
        let value = s.rows.get(code)?.q.as_ref()?.price * p.shares as f64;
        let label = s.cfg.stocks.iter().find(|x| &x.code == code)
            .map(|x| x.name.clone()).unwrap_or_else(|| code.clone());
        (value.is_finite() && value > 0.).then_some((label,value))
    }).collect();
    data.sort_by(|a,b| b.1.total_cmp(&a.1));
    if data.len() > 6 {
        let tail = data.drain(5..).map(|x| x.1).sum();
        data.push(("Other holdings".into(),tail));
    }
    data
}

pub fn overview(ui: &mut Ui, s: &State) {
    if s.cfg.positions.is_empty() { return; }
    if let Some((day, amount, n)) = daily(s) {
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!("Daily P/L   ·   {}",day.format("%d %b %Y")));
            ui.colored_label(gui::tone(amount, s.cfg.light), format!("RM {amount:+.2}"));
            ui.weak(format!("{n}/{} holdings   ·   current shares × change from previous close", s.cfg.positions.len()));
        });
    } else {
        ui.weak("Daily P/L unavailable until a refreshed quote has a previous close.");
    }
    let parts = allocation(s);
    let total: f64 = parts.iter().map(|x| x.1).sum();
    if total <= 0. { return; }
    ui.strong("Allocation by market value");
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(154.,154.), Sense::hover());
        let center = rect.center();
        let colors = [0x18b89d_u32,0x669cf5,0xd88b39,0xaf76db,0xed647d,0x8496af];
        let mut start = -std::f32::consts::FRAC_PI_2;
        ui.vertical(|ui| {
            for ((label, value), rgb) in parts.iter().zip(colors) {
                let color = Color32::from_rgb((rgb>>16) as u8,(rgb>>8) as u8,rgb as u8);
                let share = (*value/total) as f32;
                let angle = std::f32::consts::TAU * share;
                let steps = (share * 160.).ceil().max(1.) as usize;
                let mut mesh = Mesh::default();
                mesh.colored_vertex(center,color);
                for k in 0..=steps {
                    let direction = Vec2::angled(start + angle * k as f32 / steps as f32);
                    mesh.colored_vertex(center + 73. * direction,color);
                    if k>0 { mesh.add_triangle(0,k as u32,k as u32+1); }
                }
                ui.painter().add(Shape::mesh(mesh));
                start += angle;
                ui.horizontal(|ui| {
                    let (dot,_) = ui.allocate_exact_size(vec2(12.,12.),Sense::hover());
                    ui.painter().circle_filled(dot.center(),5.,color);
                    ui.label(format!("{}   ·   {:.1}%   ·   RM {:.2}", label, 100.*share, value));
                });
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    fn example() -> Config {
        let mut cfg = Config::default();
        cfg.positions.insert("8869.KL".into(), extras::Position { shares: 100, average: 3.25 });
        for name in ["Core","Income"] {
            cfg.lists.tabs.push(Tab { name: name.into(), codes: BTreeSet::from(["8869.KL".into()]) });
        }
        cfg.lists.sectors.insert("8869.KL".into(),"Materials".into());
        cfg.lists.active = 1;
        cfg.history.push("Alert example".into());
        cfg
    }
    #[test]
    fn shared_membership_and_sector_cleanup() {
        let mut c = example();
        assert!(c.lists.includes("8869.KL") && !c.lists.includes("5211.KL"));
        c.lists.cycle(false);
        assert!(c.lists.includes("8869.KL"));
        assert_eq!(c.positions.len(),1);
        c.lists.cycle(false);
        assert!(c.lists.includes("5211.KL"));
        c.lists.cycle(true);
        assert_eq!(c.lists.active,2);
        c.lists.replace("8869.KL",None);
        assert!(c.lists.tabs.iter().all(|t| t.codes.is_empty()));
        assert_eq!(c.lists.sector("8869.KL"), "Unassigned");
    }
    #[test]
    fn backup_round_trip_and_invalid_files() {
        let folder = std::env::temp_dir().join(format!("bd-backup-{}-{}",std::process::id(),now()));
        let c = example();
        let file = save_copy(&folder,&c,"manual").unwrap();
        let next = save_copy(&folder,&c,"manual").unwrap();
        assert_ne!(file,next);
        let bytes = fs::read(folder.join(file)).unwrap();
        assert!(decode(&bytes).unwrap()==c);
        let mut raw: serde_json::Value=serde_json::from_slice(&bytes).unwrap();
        raw["settings"]["cols"][0]["id"]=serde_json::json!(500);
        assert!(decode(&serde_json::to_vec(&raw).unwrap()).is_err());
        assert!(decode(br#"{"format":"BursaDeck-1","settings":{}}"#).is_err());
        assert!(decode(b"{").is_err());
        fs::remove_dir_all(folder).unwrap();
    }
    #[test]
    fn previous_settings_open_with_all_stocks() {
        let c: Config = serde_json::from_str(r#"{"stocks":[{"code":"8869.KL","name":"PMETAL"}],"positions":{"8869.KL":{"shares":100,"average":3.25}}}"#).unwrap();
        assert!(c.lists.includes("8869.KL") && c.history.is_empty());
        assert_eq!(c.positions["8869.KL"].shares,100);
    }
    #[test]
    fn daily_uses_latest_session_and_allocations_balance() {
        let mut s = State::new();
        s.cfg = example();
        let t = now();
        let data = serde_json::json!({"chart":{"result":[{"meta":{"symbol":"8869.KL","currency":"MYR"},"timestamp":[t-86400,t],"indicators":{"quote":[{"close":[2.,2.25]}]}}]}});
        let mut q = parse(data.to_string().as_bytes(),"8869.KL").unwrap();
        for (i,x) in s.cfg.stocks.iter().take(8).enumerate() {
            s.cfg.positions.insert(x.code.clone(), extras::Position{shares:100,average:3.25});
            q.stamp=if i==0 {t} else {t-86400};
            s.rows.insert(x.code.clone(),Row{q:Some(Arc::new(q.clone())),error:String::new()});
        }
        let (_,amount,n)=daily(&s).unwrap();
        assert_eq!((amount,n),(25.,1));
        let parts=allocation(&s);
        assert_eq!(parts.len(),6);
        assert_eq!(parts.iter().map(|x| x.1).sum::<f64>(),1800.);
        for r in s.rows.values_mut(){r.error="Cached".into();}
        assert!(daily(&s).is_none());
        let ctx=Context::default();
        let _=ctx.run(Default::default(),|ctx| {
            CentralPanel::default().show(ctx,|ui| overview(ui,&s));
        });
    }
}
