#![cfg_attr(windows, windows_subsystem = "windows")]
mod engine;
mod refresh;
use refresh::Monitor;
mod platform;
mod rules;
use eframe::egui::*;
use egui_extras::{Column, TableBuilder};
use engine::*;
use platform::*;
use rules::tr;
use std::{
    path::PathBuf,
    sync::{atomic::Ordering::Relaxed, mpsc::*, Arc},
    thread,
    time::{Duration, Instant},
};
const fn color(n: u32) -> Color32 {
    Color32::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8)
}
const BG: Color32 = color(0x0b1220);
const PANEL: Color32 = color(0x132033);
const MUTED: Color32 = color(0x8fa2bd);
const BLUE: Color32 = color(0x2f80ed);
const HEAD: [&str; 6] = ["name", "type", "size", "modified", "category", "full_path"];
const SORT: [&str; 5] = ["size", "modified", "name", "type", "category"];
fn main() -> eframe::Result {
    let opts = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_icon(
                eframe::icon_data::from_png_bytes(include_bytes!("../assets/disk_manager.png"))
                    .expect("Invalid Disk Manager PNG"),
            )
            .with_inner_size([1280., 820.])
            .with_min_inner_size([1080., 720.]),
        ..Default::default()
    };
    eframe::run_native(
        "Disk Manager",
        opts,
        Box::new(|cc| Ok(Box::new(App::new(&cc.egui_ctx)))),
    )
}
fn style(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    for (i, p) in [
        "C:/Windows/Fonts/segoeui.ttf",
        "C:/Windows/Fonts/meiryo.ttc",
        "C:/Windows/Fonts/YuGothM.ttc",
        "C:/Windows/Fonts/msgothic.ttc",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
    ]
    .iter()
    .enumerate()
    {
        if let Ok(data) = std::fs::read(p) {
            let key = format!("face{i}");
            fonts
                .font_data
                .insert(key.clone(), FontData::from_owned(data).into());
            let family = fonts.families.get_mut(&FontFamily::Proportional).unwrap();
            if i == 0 {
                family.insert(0, key)
            } else {
                family.push(key);
                break;
            }
        }
    }
    ctx.set_fonts(fonts);
    let mut v = Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = PANEL;
    v.extreme_bg_color = color(0x0f1828);
    v.faint_bg_color = color(0x0f1929);
    v.override_text_color = Some(color(0xedf4ff));
    v.selection.bg_fill = color(0x1f5fbf);
    v.widgets.inactive.weak_bg_fill = color(0x17243a);
    v.widgets.inactive.bg_fill = color(0x17243a);
    v.widgets.hovered.weak_bg_fill = color(0x1d2e49);
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, color(0x26364f));
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.spacing.item_spacing = vec2(9., 6.);
        s.spacing.button_padding = vec2(14., 7.);
        s.spacing.interact_size.y = 30.;
        for t in [TextStyle::Body, TextStyle::Button] {
            s.text_styles.insert(t, FontId::proportional(14.));
        }
    });
}
fn bytes(n: u64) -> String {
    let mut f = n as f64;
    for u in ["B", "KB", "MB", "GB", "TB"] {
        if f < 1024. || u == "TB" {
            return if u == "B" {
                format!("{n} B")
            } else {
                format!("{f:.2} {u}")
            };
        }
        f /= 1024.
    }
    unreachable!()
}
enum Event {
    Finish(std::result::Result<(), String>),
    Page(Query, std::result::Result<(usize, Vec<Row>), String>),
    Drives(Vec<Drive>),

    Upgrade(Update),
    Message(String),
    Restart,
}
struct App {
    tx: Sender<Event>,
    rx: Receiver<Event>,
    root: String,
    ja: bool,
    quick: bool,
    auto: bool,
    refreshing: bool,
    drives: Vec<Drive>,
    job: Option<Arc<Job>>,
    q: Query,
    rows: Vec<Row>,
    total: usize,
    selected: String,
    busy: bool,
    due: Option<Instant>,
    status: String,
    started: Instant,
    last_check: Instant,
    monitor: Option<Monitor>,
    committed: (u64, String),
    upgrade: Option<Update>,
    ready: bool,
    updating: bool,
}
impl Drop for App {
    fn drop(&mut self) {
        if let Some(j) = &self.job {
            j.cancel();
        }
    }
}
impl App {
    fn new(ctx: &Context) -> Self {
        style(ctx);
        let (tx, rx) = channel();
        let t = tx.clone();
        thread::spawn(move || {
            drive_loop(|d| t.send(Event::Drives(d)).is_ok());
        });
        let t = tx.clone();
        if cfg!(windows) {
            thread::spawn(move || {
                if let Ok(Some(u)) = check() {
                    let _ = t.send(Event::Upgrade(u));
                }
            });
        }
        let db = init(&db_path());
        let ready = db.is_ok();
        let mut status = db
            .as_ref()
            .err()
            .map(ToString::to_string)
            .unwrap_or_default();
        let (g, mut root, err, quick) = db.unwrap_or_default();
        if g > 0 {
            status = "Saved scan".into()
        }
        if err > 0 {
            status = format!("Partial / 一部エラー · {err}")
        }
        if root.is_empty() {
            root = if cfg!(windows) { "C:/" } else { "/" }.into()
        }
        let now = Instant::now();
        Self {
            tx,
            rx,
            committed: (g, root.clone()),
            root,
            ja: false,
            quick: g == 0 || quick,
            auto: false,
            refreshing: false,
            drives: vec![],
            job: None,
            q: Query {
                g,
                ..Default::default()
            },
            rows: vec![],
            total: 0,
            selected: String::new(),
            busy: false,
            due: Some(now),
            status,
            started: now,
            last_check: now,
            monitor: None,
            upgrade: None,
            ready,
            updating: false,
        }
    }
    fn start(&mut self) {
        self.begin(false)
    }
    fn begin(&mut self, refreshing: bool) {
        if self.job.is_some() || self.updating || !self.ready {
            return;
        }
        let path = PathBuf::from(self.root.trim());
        if path.as_os_str().is_empty() {
            return;
        }
        self.root = path.to_string_lossy().into_owned();
        let t = self.tx.clone();
        let j = Arc::new(Job::default());
        self.job = Some(j.clone());
        let quick = self.quick;
        self.started = Instant::now();
        if self.auto {
            if self.monitor.as_ref().is_none_or(|m| m.root != path) {
                self.monitor = Some(Monitor::start(path.clone()))
            }
            if let Some(m) = &self.monitor {
                m.clear()
            }
        }
        self.refreshing = refreshing;
        if !refreshing {
            self.q.page = 0;
            self.q.g = 0;
            self.rows.clear();
            self.total = 0;
            self.selected.clear();
        }
        self.status.clear();
        thread::spawn(move || {
            let r = scan(&db_path(), &path, quick, j.clone());
            let _ = t.send(Event::Finish(r.map_err(|e| e.to_string())));
            if let Err(e) = prune(&db_path(), j.gen.load(Relaxed)) {
                eprintln!("Index cleanup: {e}")
            }
        });
    }
    fn poll(&mut self) {
        let now = Instant::now();
        while let Ok(ev) = self.rx.try_recv() {
            match ev {
                Event::Finish(result) => {
                    let j = self.job.take().unwrap();
                    self.refreshing = false;
                    let n = j.errors.load(Relaxed);
                    if !j.committed.load(Relaxed) {
                        self.status = result
                            .err()
                            .unwrap_or_else(|| tr("status_stopped", self.ja).to_owned());
                        self.q.g = self.committed.0;
                        self.root = self.committed.1.clone();
                        self.rows.clear();
                        self.total = 0;
                        self.q.page = 0;
                        self.auto = false;
                        self.monitor = None;
                    } else {
                        self.q.g = j.gen.load(Relaxed);
                        self.committed = (self.q.g, self.root.clone());
                        self.status = if let Err(e) = result {
                            e
                        } else if n > 0 {
                            format!("Partial / 一部エラー · {n}")
                        } else {
                            format!(
                                "{} · {} · {:.1}s",
                                tr("status_done", self.ja),
                                j.count.load(Relaxed),
                                self.started.elapsed().as_secs_f32()
                            )
                        };
                    }
                    self.due = Some(now);
                    self.last_check = now;
                }
                Event::Page(q, r) => {
                    self.busy = false;
                    if q == self.q {
                        match r {
                            Ok((n, rows)) => {
                                self.total = n;
                                if self.q.page > 0 && self.q.page * 250 >= n {
                                    self.q.page = n.saturating_sub(1) / 250;
                                    self.due = Some(now)
                                }
                                self.rows = rows
                            }
                            Err(e) => self.status = e,
                        }
                    }
                }
                Event::Drives(d) => self.drives = d,
                Event::Upgrade(u) => self.upgrade = Some(u),
                Event::Message(s) => {
                    self.updating = false;
                    self.status = s
                }
                Event::Restart => std::process::exit(0),
            }
        }
        if let Some(j) = &self.job {
            if !self.refreshing {
                self.q.g = j.gen.load(Relaxed);
                if self.due.is_none() && !self.busy {
                    self.due = Some(now + Duration::from_millis(850))
                }
            }
        }
        if self.auto {
            if let Some(m) = &self.monitor {
                if m.root != PathBuf::from(self.root.trim()) {
                    self.auto = false;
                    self.monitor = None;
                } else if let Some(msg) = m.error() {
                    self.status = format!("Auto refresh · {msg}");
                    self.auto = false;
                    self.monitor = None;
                } else if self.job.is_none() && !self.updating && m.due(self.last_check) {
                    self.begin(true)
                }
            }
        }
        if !self.busy && self.q.g != 0 && self.due.is_some_and(|x| now >= x) {
            self.busy = true;
            self.due = None;
            let q = self.q.clone();
            let t = self.tx.clone();
            thread::spawn(move || {
                let r = page(&db_path(), &q).map_err(|e| e.to_string());
                let _ = t.send(Event::Page(q, r));
            });
        }
    }
    fn filters(&mut self, ui: &mut Ui) {
        let j = self.ja;
        let idle = self.job.is_none() && !self.updating;
        let old = self.q.clone();
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new(tr("title", j)).size(26.).strong());
                ui.colored_label(
                    MUTED,
                    if j {
                        "ディスク使用量アナライザー"
                    } else {
                        "Disk usage analyzer"
                    },
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button(tr("language", j)).clicked() {
                    self.ja = !j
                }
            });
        });
        ui.add_space(5.);
        Frame::new().fill(PANEL).inner_margin(14).show(ui, |ui| {
            ui.colored_label(MUTED, tr("path", j));
            ui.horizontal(|ui| {
                ui.add_enabled_ui(idle, |ui| {
                    let w = ui.available_width() - 302.;
                    ui.add_sized([w, 34.], TextEdit::singleline(&mut self.root));
                    if ui
                        .add_sized([90., 34.], Button::new(tr("browse", j)))
                        .clicked()
                    {
                        if let Some(p) = browse() {
                            self.root = p
                        }
                    }
                    if ui
                        .add_sized([90., 34.], Button::new(tr("scan", j)).fill(BLUE))
                        .clicked()
                    {
                        self.start()
                    }
                });
                if ui
                    .add_enabled(
                        self.job.as_ref().is_some_and(|x| x.running()),
                        Button::new(tr("stop", j)).min_size(vec2(82., 34.)),
                    )
                    .clicked()
                {
                    if let Some(a) = &self.job {
                        if a.cancel() {
                            self.auto = false;
                            self.monitor = None;
                        }
                    }
                }
            });
        });
        let w = (ui.available_width() - 457.) / 2.;
        ui.horizontal(|ui| {
            for (label, text) in [
                (tr("search", j), &mut self.q.search),
                (
                    if j {
                        "除外するパスの単語"
                    } else {
                        "Exclude path words"
                    },
                    &mut self.q.exclude,
                ),
            ] {
                ui.vertical(|ui| {
                    ui.set_width(w);
                    ui.colored_label(MUTED, label);
                    ui.add_sized([w, 32.], TextEdit::singleline(text));
                });
            }
            ui.vertical(|ui| {
                ui.set_width(148.);
                ui.colored_label(MUTED, tr("sort_by", j));
                ComboBox::from_id_salt("sort")
                    .width(148.)
                    .selected_text(tr(SORT[self.q.sort], j))
                    .show_ui(ui, |ui| {
                        for (i, k) in SORT.iter().enumerate() {
                            ui.selectable_value(&mut self.q.sort, i, tr(k, j));
                        }
                    });
            });
            ui.add_enabled(idle, Checkbox::new(&mut self.quick, tr("quick_mode", j)));
            if ui
                .add_enabled(
                    !self.updating,
                    Checkbox::new(&mut self.auto, if j { "自動更新" } else { "Auto refresh" }),
                )
                .changed()
            {
                if self.auto && !self.root.trim().is_empty() {
                    if self.job.is_some() {
                        self.monitor = Some(Monitor::start(PathBuf::from(self.root.trim())))
                    } else {
                        self.start()
                    }
                } else {
                    self.auto = false;
                    self.monitor = None
                }
            }
        });
        if self.q != old {
            self.q.page = 0;
            self.selected.clear();
            self.due = Some(Instant::now() + Duration::from_millis(220))
        }
        ui.colored_label(MUTED, tr("all_disk_hint", j));
        ui.add_space(4.);
        ui.horizontal(|ui| {
            ui.colored_label(MUTED, if j { "ドライブ" } else { "Drives" });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(format!("{} {}", self.total, if j { "件" } else { "items" }));
            });
        });
        let cols = if ui.available_width() >= 1120. { 3 } else { 2 };
        ScrollArea::vertical()
            .id_salt("drives")
            .max_height(172.)
            .show(ui, |ui| {
                for chunk in self.drives.chunks(cols) {
                    ui.columns(cols, |cells| {
                        for (ui, (name, total, free)) in cells.iter_mut().zip(chunk) {
                            let used = total.saturating_sub(*free);
                            let f = used as f32 / (*total).max(1) as f32;
                            let c = color(if f >= 0.85 {
                                0xef4444
                            } else if f >= 0.70 {
                                0xfacc15
                            } else {
                                0x3b82f6
                            });
                            let card = Frame::new().fill(PANEL).inner_margin(10).show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.strong(name);
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.colored_label(MUTED, format!("{:.0}%", 100. * f));
                                    });
                                });
                                ui.label(
                                    RichText::new(format!(
                                        "{} {} / {} · {} {}",
                                        if j { "使用済み" } else { "Used" },
                                        bytes(used),
                                        bytes(*total),
                                        if j { "空き" } else { "Free" },
                                        bytes(*free)
                                    ))
                                    .size(12.)
                                    .color(MUTED),
                                );
                                ui.add(
                                    ProgressBar::new(f)
                                        .fill(c)
                                        .desired_height(8.)
                                        .corner_radius(0),
                                );
                            });
                            if card.response.interact(Sense::click()).clicked() && idle {
                                self.root = name.clone()
                            }
                        }
                    });
                }
            });
    }
    fn table(&mut self, ui: &mut Ui) {
        let j = self.ja;
        ui.visuals_mut().widgets.noninteractive.bg_fill = color(0x111d30);
        let name_width = ui.available_width() * 0.22;
        TableBuilder::new(ui)
            .striped(true)
            .resizable(true)
            .sense(Sense::click())
            .auto_shrink([false, false])
            .cell_layout(Layout::left_to_right(Align::Center))
            .column(Column::initial(name_width).at_least(120.).clip(true))
            .column(Column::initial(85.).clip(true))
            .column(Column::initial(109.).clip(true))
            .column(Column::initial(142.).clip(true))
            .column(Column::initial(151.).clip(true))
            .column(Column::remainder().clip(true))
            .header(32., |mut h| {
                for k in HEAD {
                    h.col(|ui| {
                        ui.strong(tr(k, j));
                    });
                }
            })
            .body(|b| {
                b.rows(25., self.rows.len(), |mut row| {
                    let r = &self.rows[row.index()];
                    row.set_selected(r.path == self.selected);
                    let date = chrono::DateTime::from_timestamp(r.modified, 0)
                        .map(|d| {
                            d.with_timezone(&chrono::Local)
                                .format("%Y-%m-%d %H:%M")
                                .to_string()
                        })
                        .unwrap_or_default();
                    let size = match r.size {
                        -1 => tr("calculating", j).to_string(),
                        -2 => if j { "不完全" } else { "Incomplete" }.into(),
                        n => bytes(n as u64),
                    };
                    let name = r.path.rsplit('/').next().unwrap();
                    row.col(|ui| {
                        let (rect, _) = ui.allocate_exact_size(vec2(16., 16.), Sense::hover());
                        let p = ui.painter();
                        let a = rect.min;
                        if r.dir {
                            p.rect_filled(
                                Rect::from_min_size(a + vec2(0., 2.), vec2(8., 6.)),
                                1.,
                                color(0xd69c42),
                            );
                            p.rect_filled(
                                Rect::from_min_size(a + vec2(0., 5.), vec2(16., 10.)),
                                2.,
                                color(0xffcf70),
                            );
                        } else {
                            let c = color(match r.cat.as_str() {
                                "media" => 0x61dacc,
                                "programs" => 0x84a8ff,
                                "archives" => 0xd59fea,
                                _ => 0xb5c6e0,
                            });
                            p.rect_filled(rect.shrink2(vec2(2., 0.)), 2., c);
                            for y in [5., 8., 11.] {
                                p.line_segment(
                                    [a + vec2(5., y), a + vec2(11., y)],
                                    Stroke::new(1.0_f32, PANEL),
                                );
                            }
                        }
                        ui.add(Label::new(name).truncate().selectable(false))
                            .on_hover_text(&r.path);
                    });
                    for v in [
                        tr(if r.dir { "folder" } else { "file" }, j),
                        &size,
                        &date,
                        tr(&r.cat, j),
                        &r.path,
                    ] {
                        row.col(|ui| {
                            ui.add(Label::new(v).truncate().selectable(false))
                                .on_hover_text(v);
                        });
                    }
                    let resp = row.response();
                    if resp.clicked() {
                        self.selected = r.path.clone();
                        resp.request_focus()
                    }
                    if resp.double_clicked()
                        || (resp.has_focus() && resp.ctx.input(|i| i.key_pressed(Key::Enter)))
                    {
                        reveal(&r.path, r.dir)
                    }
                })
            });
    }
    fn footer(&mut self, ui: &mut Ui) {
        let j = self.ja;
        ui.horizontal(|ui| {
            let active = self.job.is_some();
            let msg = if let Some(job) = &self.job {
                let n = job.count.load(Relaxed);
                format!(
                    "{} · {n} · {:.0}/s",
                    if job.publishing() {
                        if j {
                            "整理中"
                        } else {
                            "Finalizing"
                        }
                    } else if job.stopped() {
                        if j {
                            "停止中"
                        } else {
                            "Stopping"
                        }
                    } else if j {
                        "スキャン中"
                    } else {
                        "Scanning"
                    },
                    n as f32 / self.started.elapsed().as_secs_f32().max(0.1)
                )
            } else if self.status.is_empty() {
                tr("status_ready", j).into()
            } else {
                self.status.clone()
            };
            ui.add_sized(
                [ui.available_width() - 530., 30.],
                Label::new(&msg).truncate(),
            )
            .on_hover_text(msg);
            let pages = self.total.div_ceil(250).max(1);
            let prev = self.q.page;
            if ui
                .add_enabled(
                    prev > 0,
                    Button::new(if j { "◀ 前へ" } else { "◀ Previous" }),
                )
                .clicked()
            {
                self.q.page -= 1
            }
            ui.label(format!("{} / {}", prev + 1, pages));
            if ui
                .add_enabled(
                    prev + 1 < pages,
                    Button::new(if j { "次へ ▶" } else { "Next ▶" }),
                )
                .clicked()
            {
                self.q.page += 1
            }
            if prev != self.q.page {
                self.due = Some(Instant::now());
                self.selected.clear()
            }
            let (r, _) =
                ui.allocate_exact_size(vec2(ui.available_width().min(210.), 14.), Sense::hover());
            ui.painter().rect_filled(r, 2., PANEL);
            if active {
                let pos = (self.started.elapsed().as_secs_f32() * 3.).sin() * 0.5 + 0.5;
                ui.painter().rect_filled(
                    Rect::from_min_size(
                        r.min + vec2(r.width() * 0.7 * pos, 0.),
                        vec2(r.width() * 0.3, 14.),
                    ),
                    2.,
                    BLUE,
                );
            } else if self.q.g > 0 {
                ui.painter().rect_filled(r, 2., BLUE);
            }
        });
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.poll();
        ctx.request_repaint_after(Duration::from_millis(if self.job.is_some() {
            50
        } else {
            150
        }));
        TopBottomPanel::bottom("footer")
            .frame(Frame::new().fill(BG).inner_margin(14))
            .show(ctx, |ui| self.footer(ui));
        CentralPanel::default()
            .frame(Frame::new().fill(BG).inner_margin(16))
            .show(ctx, |ui| {
                self.filters(ui);
                ui.add_space(4.);
                Frame::new()
                    .fill(color(0x111d30))
                    .inner_margin(6)
                    .show(ui, |ui| self.table(ui));
            });
        if let Some(u) = &self.upgrade {
            let j = self.ja;
            let mut later = false;
            let mut save = false;
            Window::new(if j {
                "アップデートがあります"
            } else {
                "Update available"
            })
            .collapsible(false)
            .show(ctx, |ui| {
                ui.heading(format!("v{} → v{}", env!("CARGO_PKG_VERSION"), u.version));
                ui.label(&u.notes);
                ui.horizontal(|ui| {
                    save = ui
                        .add_enabled(
                            self.job.is_none(),
                            Button::new(if j { "今すぐ更新" } else { "Update now" }),
                        )
                        .clicked();
                    later = ui
                        .button(if j { "後で通知" } else { "Remind me later" })
                        .clicked();
                });
            });
            if save {
                let u = self.upgrade.take().unwrap();
                let t = self.tx.clone();
                self.updating = true;
                self.status = if j { "更新中…" } else { "Updating…" }.into();
                thread::spawn(move || {
                    let result = install(u);
                    let _ = t.send(match result {
                        Ok(()) => Event::Restart,
                        Err(e) => Event::Message(e.to_string()),
                    });
                });
            } else if later {
                self.upgrade = None
            }
        }
    }
}
