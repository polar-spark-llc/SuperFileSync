#![cfg_attr(windows, windows_subsystem = "windows")]
use eframe::egui::{self, *};
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use superfilesync::{
    Action, Job, Method, Mode, Plan, ScanPhase, ScanProgress, app_dir, apply_with_progress,
    compare_with_progress, read_json, write_json,
};
const BG: Color32 = Color32::from_rgb(30, 32, 35);
const SIDEBAR: Color32 = Color32::from_rgb(38, 41, 45);
const PANEL: Color32 = Color32::from_rgb(44, 47, 52);
const LINE: Color32 = Color32::from_rgb(62, 66, 72);
const TEXT: Color32 = Color32::from_rgb(237, 239, 243);
const MUTED: Color32 = Color32::from_rgb(171, 179, 190);
const BLUE: Color32 = Color32::from_rgb(151, 198, 251);
const GREEN: Color32 = Color32::from_rgb(143, 209, 181);
const AMBER: Color32 = Color32::from_rgb(241, 192, 126);
fn caption(s: &str) -> RichText {
    RichText::new(s).size(11.).strong().color(MUTED)
}
fn muted(s: &str) -> RichText {
    RichText::new(s).color(MUTED)
}
fn panel() -> Frame {
    Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1., LINE))
        .corner_radius(7)
        .inner_margin(14)
}
fn size(n: u64) -> String {
    if n < 1024 {
        return format!("{n} B");
    }
    let mut f = n as f64;
    for u in ["KiB", "MiB", "GiB", "TiB"] {
        f /= 1024.;
        if f < 1024. || u == "TiB" {
            return format!("{f:.1} {u}");
        }
    }
    unreachable!()
}
fn heading(ui: &mut Ui, top: &str, title: &str, sub: &str) {
    ui.label(caption(top));
    ui.add_space(4.);
    ui.label(RichText::new(title).size(30.).strong().color(TEXT));
    ui.label(muted(sub));
    ui.add_space(14.);
}
fn mark(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(32., 32.), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 8, BLUE);
    let o = rect.min;
    for (y, dir) in [(11., 1.), (21., -1.)] {
        let (a, b) = if dir > 0. { (7., 25.) } else { (25., 7.) };
        let s = Stroke::new(2., BG);
        p.line_segment([o + vec2(a, y), o + vec2(b, y)], s);
        p.line_segment([o + vec2(b, y), o + vec2(b - 5. * dir, y - 4. * dir)], s);
    }
}
fn icon(ui: &mut Ui, folder: bool) {
    let (rect, _) = ui.allocate_exact_size(vec2(18., 18.), Sense::hover());
    let p = ui.painter();
    let o = rect.min;
    if folder {
        p.rect_filled(
            Rect::from_min_size(o + vec2(1., 3.), vec2(7., 5.)),
            2,
            AMBER,
        );
        p.rect_filled(
            Rect::from_min_size(o + vec2(1., 6.), vec2(16., 10.)),
            2,
            AMBER,
        );
    } else {
        p.rect_stroke(
            Rect::from_min_size(o + vec2(3., 2.), vec2(11., 14.)),
            2,
            Stroke::new(1.4, BLUE),
            StrokeKind::Inside,
        );
        for y in [7., 10.] {
            p.line_segment([o + vec2(6., y), o + vec2(11., y)], Stroke::new(1., BLUE));
        }
    }
}
fn folder(ui: &mut Ui, id: &str, title: &str, value: &mut String) {
    panel().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            icon(ui, true);
            ui.label(caption(title));
        });
        ui.horizontal(|ui| {
            let w = (ui.available_width() - 68.).max(30.);
            ui.add_sized(
                [w, 27.],
                TextEdit::singleline(value)
                    .id_salt(id)
                    .vertical_align(Align::Center)
                    .hint_text("Choose a folder…")
                    .clip_text(true),
            );
            if ui.button("Browse").clicked()
                && let Some(p) = rfd::FileDialog::new().pick_folder()
            {
                *value = p.display().to_string();
            }
        });
    });
}
#[derive(Serialize, Deserialize, Clone)]
struct Run {
    at: u64,
    mode: String,
    left: String,
    right: String,
    result: String,
}
mod scan_view;
use scan_view::ScanView;
enum Event {
    Scan(ScanView),
    Plan(Box<Plan>),
    Applied(usize),
    Error(String),
    Progress(usize, usize, String),
}
#[derive(PartialEq, Eq, Clone, Copy)]
enum Page {
    Workspace,
    Jobs,
    History,
    Guide,
}
struct App {
    job: Job,
    plan: Option<Plan>,
    store: PathBuf,
    page: Page,
    receiver: Option<Receiver<Event>>,
    status: String,
    error: bool,
    search: String,
    confirm: bool,
    recent: Vec<PathBuf>,
    history: Vec<Run>,
    active_sync: bool,
    progress: f32,
    scan: Option<ScanView>,
    started: Instant,
}
impl App {
    fn new(cc: &eframe::CreationContext<'_>, store: PathBuf) -> Self {
        let ctx = &cc.egui_ctx;
        let mut st = (*ctx.style()).clone();
        st.visuals = Visuals::dark();
        st.visuals.override_text_color = Some(TEXT);
        st.visuals.panel_fill = BG;
        st.visuals.window_fill = SIDEBAR;
        st.visuals.extreme_bg_color = Color32::from_rgb(33, 36, 40);
        st.visuals.selection.bg_fill = Color32::from_rgb(57, 82, 111);
        st.visuals.widgets.inactive.bg_fill = Color32::from_rgb(57, 61, 68);
        st.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1., LINE);
        st.spacing.item_spacing = vec2(8., 7.);
        st.spacing.button_padding = vec2(10., 6.);
        ctx.set_style(st);
        let mut app = Self {
            job: Job::default(),
            plan: None,
            page: Page::Workspace,
            recent: read_json(&store.join("recent.json")).unwrap_or_default(),
            history: read_json(&store.join("history.json")).unwrap_or_default(),
            store,
            receiver: None,
            status: "Ready to compare".into(),
            error: false,
            search: String::new(),
            confirm: false,
            active_sync: false,
            progress: 0.,
            scan: None,
            started: Instant::now(),
        };
        let mut args = std::env::args_os().skip(1);
        if let Some(first) = args.next() {
            if first == "--preview" {
                if let Some(p) = args.next() {
                    match read_json::<Job>(Path::new(&p)) {
                        Ok(j) => {
                            app.job = j;
                            #[cfg(feature = "doc-screenshot")]
                            if std::env::var_os("EFRAME_SCREENSHOT_TO").is_some() {
                                match superfilesync::compare(&app.job, &app.store) {
                                    Ok(p) => {
                                        app.plan = Some(p);
                                        app.status = "Comparison complete".into()
                                    }
                                    Err(e) => app.message(Err(e), ""),
                                }
                            } else {
                                app.begin(false, ctx)
                            }
                            #[cfg(not(feature = "doc-screenshot"))]
                            app.begin(false, ctx)
                        }
                        Err(e) => app.message(Err(e), ""),
                    }
                }
            } else {
                app.load_job(Path::new(&first));
            }
        }
        app
    }
    fn message(&mut self, result: Result<(), String>, ok: &str) {
        match result {
            Ok(()) => {
                self.status = ok.into();
                self.error = false
            }
            Err(e) => {
                self.status = e;
                self.error = true
            }
        }
    }
    fn remember(&mut self, p: &Path) -> Result<(), String> {
        self.recent.retain(|x| x != p);
        self.recent.insert(0, p.to_owned());
        self.recent.truncate(20);
        write_json(&self.store.join("recent.json"), &self.recent)
    }
    fn load_job(&mut self, path: &Path) {
        match read_json::<Job>(path) {
            Ok(j) => {
                self.job = j;
                self.plan = None;
                self.page = Page::Workspace;
                let result = self.remember(path);
                self.message(result, "Job opened. Compare to see changes.")
            }
            Err(e) => self.message(Err(e), ""),
        }
    }
    fn open(&mut self) {
        if let Some(p) = rfd::FileDialog::new()
            .add_filter("Sync job", &["json"])
            .pick_file()
        {
            self.load_job(&p)
        }
    }
    fn save(&mut self) {
        if let Some(p) = rfd::FileDialog::new()
            .add_filter("Sync job", &["json"])
            .set_file_name("folder-sync.json")
            .save_file()
        {
            let r = write_json(&p, &self.job).and_then(|_| self.remember(&p));
            self.message(r, "Job saved")
        }
    }
    fn begin(&mut self, sync: bool, ctx: &Context) {
        let (tx, rx) = mpsc::channel();
        let j = self.job.clone();
        let store = self.store.clone();
        let p = self.plan.take();
        let ctx = ctx.clone();
        self.receiver = Some(rx);
        self.active_sync = sync;
        self.started = Instant::now();
        self.progress = 0.;
        self.scan = None;
        self.error = false;
        self.status = if sync {
            "Rechecking the preview…"
        } else {
            "Comparing folders…"
        }
        .into();
        thread::spawn(move || {
            let mut last: Option<(ScanPhase, Instant)> = None;
            let mut phase_start = Instant::now();
            let mut report = |p: ScanProgress<'_>| {
                let now = Instant::now();
                if last.is_none_or(|(phase, _)| phase != p.phase) {
                    phase_start = now
                }
                if last.is_none_or(|(phase, at)| {
                    phase != p.phase || now - at >= Duration::from_millis(150)
                }) {
                    last = Some((p.phase, now));
                    let _ = tx.send(Event::Scan(ScanView::new(p, phase_start, now)));
                    ctx.request_repaint();
                }
            };
            let event = if sync {
                let mut tick = Instant::now();
                let reviewed = p.expect("reviewed plan");
                let res = apply_with_progress(
                    &reviewed,
                    |i, n, name| {
                        if i == 0 || i == n || tick.elapsed() > Duration::from_millis(100) {
                            let _ = tx.send(Event::Progress(i, n, name.into()));
                            ctx.request_repaint();
                            tick = Instant::now()
                        }
                    },
                    &mut report,
                );
                match res {
                    Ok(()) => Event::Applied(reviewed.skipped.len()),
                    Err(e) => Event::Error(e),
                }
            } else {
                match compare_with_progress(&j, &store, &mut report) {
                    Ok(p) => Event::Plan(Box::new(p)),
                    Err(e) => Event::Error(e),
                }
            };
            let _ = tx.send(event);
            ctx.request_repaint();
        });
    }
    fn poll(&mut self) {
        while let Some(rx) = &self.receiver {
            let ev = match rx.try_recv() {
                Ok(ev) => ev,
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    Event::Error("The scan worker stopped unexpectedly. Compare again.".into())
                }
            };
            match ev {
                Event::Scan(s) => {
                    self.scan = Some(s);
                    continue;
                }
                Event::Progress(i, n, s) => {
                    self.scan = None;
                    self.status = format!("{i} of {n}   {s}");
                    self.progress = i as f32 / n.max(1) as f32;
                    continue;
                }
                Event::Plan(p) => {
                    self.status = if p.conflicts() > 0 {
                        format!(
                            "{} conflict(s). Resolve them before synchronizing.",
                            p.conflicts()
                        )
                    } else {
                        "Comparison complete".into()
                    };
                    if !p.skipped.is_empty() {
                        self.status
                            .push_str(&format!(" · {} skipped", p.skipped.len()));
                    }
                    self.plan = Some(*p)
                }
                Event::Applied(skipped) => {
                    self.status = format!(
                        "Synchronization complete in {:.1} s",
                        self.started.elapsed().as_secs_f32()
                    );
                    if skipped > 0 {
                        self.status.push_str(&format!(" · {skipped} skipped"));
                    }
                }
                Event::Error(e) => {
                    self.status = e;
                    self.error = true
                }
            }
            if self.active_sync {
                self.history.insert(
                    0,
                    Run {
                        at: SystemTime::now()
                            .duration_since(UNIX_EPOCH)
                            .unwrap_or_default()
                            .as_secs(),
                        mode: self.job.mode.label().into(),
                        left: self.job.left.clone(),
                        right: self.job.right.clone(),
                        result: self.status.clone(),
                    },
                );
                self.history.truncate(100);
                if let Err(e) = write_json(&self.store.join("history.json"), &self.history) {
                    self.status.push_str(&format!(". Could not save log: {e}"));
                    self.error = true
                }
            }
            self.scan = None;
            self.receiver = None;
            self.active_sync = false;
        }
    }
    fn workspace(&mut self, ui: &mut Ui, ctx: &Context) {
        heading(
            ui,
            "WORKSPACE   /   SYNCHRONIZATION",
            "Folder sync",
            "Choose two folders, compare their contents, and review the changes.",
        );
        let old = self.job.clone();
        ui.columns(2, |c| {
            folder(&mut c[0], "left", "LEFT FOLDER", &mut self.job.left);
            folder(&mut c[1], "right", "RIGHT FOLDER", &mut self.job.right);
        });
        ui.add_space(5.);
        ui.horizontal(|ui| {
            ui.label(caption("SYNC MODE"));
            for m in [Mode::Update, Mode::Mirror, Mode::TwoWay] {
                ui.selectable_value(&mut self.job.mode, m, m.label());
            }
        });
        ui.label(muted(match self.job.mode {
            Mode::Update => "Copy new and newer files to the right. Keep right-only files.",
            Mode::Mirror => {
                "Make the right folder match the left. Archive replaced and removed files."
            }
            Mode::TwoWay => {
                "Send changes in both directions using the last successful two-way sync."
            }
        }));
        ui.collapsing("Comparison and filters", |ui| {
            ui.horizontal(|ui| {
                ui.label("Compare by");
                ui.selectable_value(&mut self.job.method, Method::Content, "Content");
                ui.selectable_value(&mut self.job.method, Method::TimeSize, "Time and size");
            });
            egui::Grid::new("filters").show(ui, |ui| {
                ui.label("Include");
                ui.add(
                    TextEdit::singleline(&mut self.job.include)
                        .hint_text("All files")
                        .desired_width(340.),
                );
                ui.end_row();
                ui.label("Exclude");
                ui.add(
                    TextEdit::singleline(&mut self.job.exclude)
                        .hint_text("e.g. **/*.tmp; **/cache")
                        .desired_width(340.),
                );
                ui.end_row();
            });
        });
        if self.job != old {
            self.plan = None;
            self.error = false;
            self.status = "Settings changed. Compare to refresh the preview.".into();
        }
        ui.separator();
        ui.horizontal(|ui| {
            if ui
                .add(
                    Button::new(RichText::new("Compare folders").color(BG).strong())
                        .fill(BLUE)
                        .min_size(vec2(130., 32.)),
                )
                .clicked()
            {
                self.begin(false, ctx)
            }
            let available = self
                .plan
                .as_ref()
                .is_some_and(|p| p.conflicts() == 0 && (!p.rows.is_empty() || p.is_two_way()));
            if ui
                .add_enabled(
                    available,
                    Button::new("Synchronize…").min_size(vec2(118., 32.)),
                )
                .clicked()
            {
                self.confirm = true
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Save job").clicked() {
                    self.save()
                }
            });
        });
        ui.add_space(10.);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Change preview").size(20.).strong());
            if let Some(p) = &self.plan {
                ui.label(muted(&format!(
                    "{} actions   ·   {} to copy   ·   {} equal",
                    p.rows.len(),
                    size(p.bytes()),
                    p.equal
                )));
            }
        });
        ui.separator();
        if let Some(p) = &self.plan {
            if !p.skipped.is_empty() {
                egui::CollapsingHeader::new(
                    RichText::new(format!("Skipped entries ({})", p.skipped.len())).color(AMBER),
                )
                .id_salt("skipped-entries")
                .show(ui, |ui| {
                    ui.label(muted("These paths are left untouched in both folders."));
                    ScrollArea::vertical()
                        .id_salt("skip-list")
                        .max_height(105.)
                        .show_rows(ui, 20., p.skipped.len(), |ui, range| {
                            for i in range {
                                let e = &p.skipped[i];
                                let line =
                                    format!("{}   /   {}   ·   {}", e.side, e.path, e.reason);
                                ui.add(Label::new(&line).truncate()).on_hover_text(&line);
                            }
                        });
                });
            }
            if p.rows.is_empty() {
                ui.label("No changes to apply.");
                if p.is_two_way() {
                    ui.label(muted(
                        "Synchronize to record this comparison as the two-way baseline.",
                    ));
                }
                return;
            }
            ui.add(
                TextEdit::singleline(&mut self.search)
                    .hint_text("Find a path in the preview…")
                    .desired_width(f32::INFINITY),
            );
            let w = ui.available_width();
            let widths = [w * 0.39, w * 0.19, w * 0.28, (w * 0.14 - 36.).max(30.)];
            let cell = |ui: &mut Ui, w: f32, t: RichText| {
                ui.allocate_ui_with_layout(
                    vec2(w, 24.),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.set_width(w);
                        ui.add(Label::new(t.clone()).truncate()).on_hover_text(t);
                    },
                );
            };
            ui.horizontal(|ui| {
                for (t, w) in ["RELATIVE PATH", "ACTION", "REASON", "COPY SIZE"]
                    .iter()
                    .zip(widths)
                {
                    cell(ui, w, caption(t));
                }
            });
            let query = self.search.to_lowercase();
            let rows: Vec<_> = p
                .rows
                .iter()
                .filter(|r| query.is_empty() || r.path.to_lowercase().contains(&query))
                .collect();
            ScrollArea::vertical().id_salt("preview").show_rows(
                ui,
                28.,
                rows.len(),
                |ui, range| {
                    for i in range {
                        let r = rows[i];
                        ui.horizontal(|ui| {
                            icon(ui, r.dir);
                            cell(ui, widths[0] - 26., RichText::new(&r.path));
                            let color = match r.action {
                                Action::ToRight | Action::ToLeft => GREEN,
                                _ => AMBER,
                            };
                            cell(ui, widths[1], RichText::new(r.action.label()).color(color));
                            cell(ui, widths[2], muted(r.reason));
                            cell(
                                ui,
                                widths[3],
                                muted(&if !r.dir
                                    && matches!(r.action, Action::ToRight | Action::ToLeft)
                                {
                                    size(r.bytes)
                                } else {
                                    "·".into()
                                }),
                            );
                        });
                    }
                },
            );
        } else {
            ui.add_space(24.);
            ui.vertical_centered(|ui| {
                icon(ui, true);
                ui.label(
                    RichText::new("Your preview will appear here")
                        .size(17.)
                        .strong(),
                );
                ui.label(muted("Compare folders to see each proposed action."));
            });
        }
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.poll();
        let busy = self.receiver.is_some();
        let enabled = !busy && !self.confirm;
        TopBottomPanel::bottom("status")
            .frame(
                Frame::new()
                    .fill(SIDEBAR)
                    .inner_margin(Margin::symmetric(16, 7)),
            )
            .show(ctx, |ui| {
                if let Some(scan) = &self.scan {
                    scan.show(ui, self.started.elapsed());
                    return;
                }
                ui.horizontal_wrapped(|ui| {
                    if busy {
                        ui.spinner();
                    }
                    ui.label(
                        RichText::new(if self.error {
                            "Attention"
                        } else if busy {
                            "Working"
                        } else {
                            "Status"
                        })
                        .strong()
                        .color(if self.error { AMBER } else { BLUE }),
                    );
                    ui.label(&self.status);
                    if busy {
                        ui.label(muted(&format!(
                            "Elapsed {}",
                            scan_view::duration(self.started.elapsed().as_secs())
                        )));
                    }
                    if self.active_sync {
                        ui.add(ProgressBar::new(self.progress).desired_width(110.));
                    }
                });
            });
        SidePanel::left("rail")
            .exact_width(184.)
            .resizable(false)
            .frame(Frame::new().fill(SIDEBAR).inner_margin(16))
            .show(ctx, |ui| {
                ui.add_space(7.);
                ui.horizontal(|ui| {
                    mark(ui);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("SuperFileSync").strong().size(17.));
                        ui.label(caption("POLAR SPARK"));
                    });
                });
                ui.add_space(30.);
                ui.label(caption("LIBRARY"));
                ui.add_enabled_ui(enabled, |ui| {
                    for (p, t) in [
                        (Page::Workspace, "Folder sync"),
                        (Page::Jobs, "Saved jobs"),
                        (Page::History, "Run history"),
                        (Page::Guide, "Quick guide"),
                    ] {
                        if ui
                            .add_sized(
                                [ui.available_width(), 32.],
                                Button::new(t).selected(self.page == p),
                            )
                            .clicked()
                        {
                            self.page = p;
                        }
                    }
                });
                ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                    ui.label(muted(concat!("Version ", env!("CARGO_PKG_VERSION"))));
                    ui.separator();
                });
            });
        CentralPanel::default().frame(Frame::new().fill(BG).inner_margin(24)).show(ctx,|ui|{ui.add_enabled_ui(enabled,|ui|{match self.page{Page::Workspace=>self.workspace(ui,ctx),Page::Jobs=>{heading(ui,"LIBRARY   /   JOBS","Saved jobs","Open a saved folder pair with its comparison and filter settings.");if ui.button("Open job file…").clicked(){self.open()}ui.separator();ui.label(caption("RECENTLY OPENED"));if self.recent.is_empty(){ui.label(muted("Save a job from Folder sync to keep it here."));}let paths=self.recent.clone();ScrollArea::vertical().show(ui,|ui|{for p in &paths{if ui.button(p.display().to_string()).clicked(){self.load_job(p);}}});},
Page::History=>{heading(ui,"LIBRARY   /   ACTIVITY","Run history","The last 100 desktop sync attempts on this computer.");if self.history.is_empty(){ui.label(muted("Completed sync attempts will appear here."));}ScrollArea::vertical().show(ui,|ui|{for h in &self.history{panel().show(ui,|ui|{let days=SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs().saturating_sub(h.at)/60;ui.label(caption(&format!("{}   ·   {} min ago",h.mode,days)));ui.strong(&h.result);ui.label(muted(&format!("{}   /   {}",h.left,h.right)));});}});},
Page::Guide=>{heading(ui,"HELP   /   GETTING STARTED","Quick guide","A safe first sync takes three steps.");for(t,d)in [("01   Choose folders","Start with two test folders. Update and Mirror both use the left folder as their source."),("02   Compare and review","Review every proposed action. Resolve conflicts by copying any version you wish to keep to a safe location, then aligning the files."),("03   Synchronize","Confirm the reviewed plan. Prior versions are kept in .superfilesync-history in the changed folder."),("Recover a version","Close the job. Copy a file from its run folder in .superfilesync-history back to its original relative path, then compare again.")]{ui.strong(t);ui.label(muted(d));ui.add_space(8.);}}}});});
        if self.confirm {
            Window::new("Review synchronization")
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    if let Some(p) = &self.plan {
                        ui.label(format!(
                            "{} mode   ·   {} actions   ·   {} to copy",
                            self.job.mode.label(),
                            p.rows.len(),
                            size(p.bytes())
                        ));
                        ui.label(
                            "Replaced and removed files are kept in the changed folder’s history.",
                        );
                    }
                    ui.horizontal(|ui| {
                        if ui.button("Cancel").clicked() {
                            self.confirm = false
                        }
                        if ui.button("Apply changes").clicked() {
                            self.confirm = false;
                            self.begin(true, ctx)
                        }
                    });
                });
        }
        if busy {
            ctx.request_repaint_after(Duration::from_millis(150));
        }
    }
}
fn main() -> eframe::Result {
    let store = match app_dir() {
        Ok(p) => p,
        Err(e) => {
            rfd::MessageDialog::new()
                .set_title("SuperFileSync")
                .set_description(e)
                .show();
            return Ok(());
        }
    };
    eframe::run_native(
        "SuperFileSync",
        eframe::NativeOptions {
            viewport: ViewportBuilder::default()
                .with_inner_size([1120., 760.])
                .with_min_inner_size([840., 650.]),
            ..Default::default()
        },
        Box::new(|cc| Ok(Box::new(App::new(cc, store)))),
    )
}
