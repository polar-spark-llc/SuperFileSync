use super::*;
use std::sync::mpsc::TryRecvError;
use superfilesync::schedule::{self, Task};

#[derive(Default)]
pub(super) struct Schedules {
    tasks: Vec<Task>,
    rx: Option<Receiver<Result<Vec<Task>, String>>>,
    loaded: bool,
    job: Option<PathBuf>,
    config: Option<Job>,
    cadence: usize,
    time: String,
    signed_out: bool,
    remove_prompt: bool,
    feedback: String,
    failed: bool,
    last_message: Option<String>,
}
impl Schedules {
    pub(super) fn select(&mut self, path: PathBuf, store: &Path) {
        self.failed = false;
        self.feedback.clear();
        self.remove_prompt = false;
        self.config = match read_json::<Job>(&path) {
            Ok(j) => Some(j),
            Err(e) => {
                self.failed = true;
                self.feedback = e;
                None
            }
        };
        self.cadence = 0;
        self.time = "09:00".into();
        self.signed_out = false;
        if let Some(t) = self.tasks.iter().find(|t| t.job == path) {
            self.cadence = usize::from(t.cadence == "Weekdays");
            self.time = t.time.clone();
            self.signed_out = t.signed_out;
        }
        self.last_message = schedule::last_outcome(store, &path).map(|o| o.message);
        self.job = Some(path)
    }
    fn start(
        &mut self,
        ctx: &Context,
        msg: &str,
        op: impl FnOnce() -> Result<Vec<Task>, String> + Send + 'static,
    ) {
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.failed = false;
        self.feedback = msg.into();
        let ctx = ctx.clone();
        thread::spawn(move || {
            let _ = tx.send(op());
            ctx.request_repaint();
        });
    }
    fn refresh(&mut self, ctx: &Context) {
        self.start(ctx, "Reading Windows tasks…", schedule::list)
    }
    pub(super) fn show(&mut self, ui: &mut Ui, ctx: &Context, store: &Path) {
        if !self.loaded {
            self.loaded = true;
            self.refresh(ctx)
        }
        if let Some(rx) = &self.rx {
            let reply = match rx.try_recv() {
                Ok(r) => Some(r),
                Err(TryRecvError::Disconnected) => {
                    Some(Err("Task Scheduler worker stopped".into()))
                }
                Err(TryRecvError::Empty) => None,
            };
            if let Some(r) = reply {
                self.rx = None;
                match r {
                    Ok(tasks) => {
                        self.tasks = tasks;
                        if let Some(p) = self.job.clone() {
                            self.select(p, store)
                        }
                        if !self.failed {
                            self.feedback = "Up to date with Windows Task Scheduler".into();
                        }
                    }
                    Err(e) => {
                        self.failed = true;
                        self.feedback = e
                    }
                }
            }
        }
        heading(
            ui,
            "AUTOMATION   /   WINDOWS",
            "Schedules",
            "Run saved jobs automatically, even when SuperFileSync is closed.",
        );
        let busy = self.rx.is_some();
        ScrollArea::vertical()
            .id_salt("schedule-page")
            .show(ui, |ui| {
                ui.add_enabled_ui(!busy, |ui| {
                    self.task_picker(ui, ctx, store);
                    self.task_settings(ui, ctx);
                });
                if !self.feedback.is_empty() {
                    ui.separator();
                    ui.horizontal_wrapped(|ui| {
                        if busy {
                            ui.spinner();
                        }
                        ui.colored_label(if self.failed { AMBER } else { MUTED }, &self.feedback);
                    });
                }
            });
        if busy {
            ctx.request_repaint_after(Duration::from_millis(150));
        }
    }
    fn task_picker(&mut self, ui: &mut Ui, ctx: &Context, store: &Path) {
        let busy = self.rx.is_some();
        ui.horizontal(|ui| {
            ui.strong("Scheduled jobs");
            ui.label(caption(&format!("{:02}", self.tasks.len())));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Refresh").clicked() {
                    self.refresh(ctx)
                }
            });
        });
        let mut select = None;
        if self.tasks.is_empty() {
            ui.label(muted(if busy {
                "Reading registered jobs…"
            } else {
                "No registered jobs to show."
            }));
        }
        for t in &self.tasks {
            panel().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.strong(t.job.file_stem().unwrap_or_default().to_string_lossy());
                        ui.label(muted(&format!(
                            "{} at {}   ·   Next {}",
                            t.cadence, t.time, t.next
                        )));
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .button("Manage")
                            .on_hover_text(t.job.display().to_string())
                            .clicked()
                        {
                            select = Some(t.job.clone())
                        }
                    });
                });
            });
        }
        if let Some(p) = select {
            self.select(p, store)
        }
        ui.add_space(8.);
        ui.separator();
        ui.horizontal(|ui| {
            ui.strong("Schedule settings");
            if ui.button("Choose saved job…").clicked()
                && let Some(p) = rfd::FileDialog::new()
                    .add_filter("Sync job", &["json"])
                    .pick_file()
            {
                self.select(p, store)
            }
        });
    }
    fn task_settings(&mut self, ui: &mut Ui, ctx: &Context) {
        if let Some(path) = self.job.clone() {
            let existing = self.tasks.iter().find(|t| t.job == path).cloned();
            panel().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(caption("SAVED JOB"));
                ui.label(path.display().to_string());
                if let Some(j) = &self.config {
                    ui.label(RichText::new(format!("{} mode", j.mode.label())).color(BLUE));
                    ui.label(muted(&format!("Left   {}", j.left)));
                    ui.label(muted(&format!("Right   {}", j.right)));
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Repeat");
                ui.selectable_value(&mut self.cadence, 0, "Daily");
                ui.selectable_value(&mut self.cadence, 1, "Weekdays");
                ui.add_space(12.);
                ui.label("Local time");
                ui.add_sized(
                    [65., 28.],
                    TextEdit::singleline(&mut self.time)
                        .vertical_align(Align::Center)
                        .hint_text("HH:MM"),
                );
            });
            ui.checkbox(&mut self.signed_out, "Also run while signed out");
            ui.label(muted(if self.signed_out{"Uses your Windows account without storing a password. Use local, unencrypted folders."}else{"Runs under your Windows account while you are signed in. The desktop app can be closed."}));
            if let Some(j) = &self.config {
                ui.colored_label(if j.mode==Mode::Update{MUTED}else{AMBER},match j.mode{Mode::Mirror=>"Automatic Mirror runs can archive right-only files without a confirmation.",Mode::TwoWay=>"Automatic Two-way runs propagate edits and deletions. Conflicts stop the run.",Mode::Update=>"Automatic runs apply the saved job without asking for confirmation."});
            }
            let valid = schedule::valid_time(&self.time);
            if !valid {
                ui.colored_label(AMBER, "Enter a time from 00:00 to 23:59.");
            }
            ui.horizontal(|ui| {
                let action = if existing.is_some() {
                    "Update schedule"
                } else {
                    "Create schedule"
                };
                if ui
                    .add_enabled(
                        self.config.is_some() && valid,
                        Button::new(RichText::new(action).color(BG).strong()).fill(BLUE),
                    )
                    .clicked()
                {
                    let p = path.clone();
                    let cadence = if self.cadence == 1 {
                        "Weekdays"
                    } else {
                        "Daily"
                    };
                    let time = self.time.clone();
                    let out = self.signed_out;
                    self.start(ctx, "Saving schedule…", move || {
                        schedule::save(&p, cadence, &time, out)
                    });
                }
                if existing.is_some() && ui.button("Remove schedule…").clicked() {
                    self.remove_prompt = true
                }
            });
            if self.remove_prompt {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Stop future runs of this job?");
                    if ui.button("Keep schedule").clicked() {
                        self.remove_prompt = false
                    }
                    if ui.button("Remove schedule").clicked() {
                        let p = path.clone();
                        self.remove_prompt = false;
                        self.start(ctx, "Removing schedule…", move || schedule::remove(&p));
                    }
                });
            }
            if let Some(t) = existing {
                ui.separator();
                ui.label(caption("LAST SCHEDULED RUN"));
                let status = if t.running {
                    "Running".into()
                } else if t.last == "Never" {
                    "No runs yet".into()
                } else {
                    match t.result {
                        0 => "Completed".into(),
                        2 => "Stopped on conflicts".into(),
                        v => format!("Windows result {v}"),
                    }
                };
                ui.label(format!("{status}   ·   {}", t.last));
                if t.last != "Never"
                    && let Some(detail) = &self.last_message
                {
                    ui.label(muted(detail));
                }
            }
        } else {
            ui.label(muted(
                "Choose a saved JSON job, or use Schedule job from the folder workspace.",
            ));
        }
    }
}
