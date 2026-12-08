use super::*;
pub(super) struct ScanView {
    phase: ScanPhase,
    path: String,
    done: u64,
    total: Option<u64>,
    files: (u64, u64),
    phase_start: Instant,
    last_work: Instant,
}
pub(super) fn duration(s: u64) -> String {
    if s < 60 {
        format!("{s}s")
    } else if s < 3600 {
        format!("{}m {:02}s", s / 60, s % 60)
    } else {
        format!("{}h {:02}m", s / 3600, (s % 3600) / 60)
    }
}
impl ScanView {
    pub(super) fn new(p: ScanProgress<'_>, phase_start: Instant, now: Instant) -> Self {
        let path = match (p.side.is_empty(), p.path.is_empty()) {
            (false, false) => format!("{} folder  /  {}", p.side, p.path),
            (false, true) => format!("{} folder", p.side),
            _ => p.path.to_owned(),
        };
        Self {
            phase: p.phase,
            path,
            done: p.done,
            total: p.total,
            files: (p.files_done, p.files_total),
            phase_start,
            last_work: now,
        }
    }
    fn work(&self) -> Option<(u64, u64)> {
        let total = self.total?;
        if self.phase == ScanPhase::Reading && total == 0 {
            Some(self.files)
        } else {
            Some((self.done, total))
        }
    }
    fn eta(&self, now: Instant) -> Option<u64> {
        let (mut done, mut total) = self.work()?;
        if self.phase == ScanPhase::Reading && done == total && self.files.0 < self.files.1 {
            (done, total) = self.files;
        }
        let seconds = (self.last_work - self.phase_start).as_secs_f64();
        if done == 0
            || done >= total
            || seconds < 0.75
            || now - self.last_work >= Duration::from_secs(5)
        {
            return None;
        }
        Some((seconds * (total - done) as f64 / done as f64).ceil() as u64)
    }
    pub(super) fn show(&self, ui: &mut Ui, elapsed: Duration) {
        let now = Instant::now();
        let idle = (now - self.last_work).as_secs();
        let title = match self.phase {
            ScanPhase::Finding => "Finding files",
            ScanPhase::Reading => "Reading file contents",
            ScanPhase::Matching => "Comparing paths",
        };
        let counts = match self.phase {
            ScanPhase::Finding => format!("{} entries found", self.done),
            ScanPhase::Reading => format!(
                "{} / {} files   ·   {} / {}",
                self.files.0,
                self.files.1,
                size(self.done),
                size(self.total.unwrap_or(0))
            ),
            ScanPhase::Matching => self.total.map_or_else(
                || "Preparing file list".into(),
                |t| format!("{} / {t} paths", self.done),
            ),
        };
        ui.horizontal_wrapped(|ui| {
            if let Some((done, total)) = self.work().filter(|(_, t)| *t > 0) {
                ui.add(
                    ProgressBar::new((done as f64 / total as f64) as f32)
                        .desired_width(115.)
                        .show_percentage(),
                );
            } else {
                ui.spinner();
            }
            ui.strong(title);
            ui.label(counts);
            ui.label(muted(&format!("Elapsed {}", duration(elapsed.as_secs()))));
            if idle >= 5 {
                ui.colored_label(AMBER, format!("No scan update for {}", duration(idle)));
            } else if let Some(eta) = self.eta(now) {
                ui.label(format!("About {} left in this phase", duration(eta)));
            } else if self.phase == ScanPhase::Finding {
                ui.label(muted("Estimating after discovery"));
            } else if self.total == Some(self.done) && self.files.0 == self.files.1 {
                ui.label(muted("Finishing this phase"));
            } else {
                ui.label(muted("Estimating…"));
            }
        });
        if !self.path.is_empty() {
            ui.add(Label::new(muted(&self.path)).truncate())
                .on_hover_text(&self.path);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn observation(start: Instant) -> ScanView {
        ScanView::new(
            ScanProgress {
                phase: ScanPhase::Reading,
                side: "Left",
                path: "data",
                done: 25,
                total: Some(100),
                files_done: 0,
                files_total: 1,
            },
            start,
            start + Duration::from_secs(2),
        )
    }
    #[test]
    fn eta_uses_measured_work_and_stops_on_silence() {
        let start = Instant::now();
        let mut v = observation(start);
        assert_eq!(v.eta(v.last_work), Some(6));
        assert_eq!(v.eta(v.last_work + Duration::from_secs(5)), None);
        v.total = None;
        assert_eq!(v.eta(v.last_work), None);
    }
    #[test]
    fn empty_files_and_warmup() {
        let start = Instant::now();
        let mut v = observation(start);
        v.done = 0;
        v.total = Some(0);
        v.files = (1, 4);
        assert_eq!(v.eta(v.last_work), Some(6));
        v.last_work = start;
        assert_eq!(v.eta(start), None);
    }
}
