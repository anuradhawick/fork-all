use fork_all_core::model::Recording;

pub struct TimelineState {
    pub follow: bool,
    pub(crate) filter: String,
    pub(crate) show_threads: bool,
    pub(crate) show_children: bool,
    pub(crate) start_ns: f64,
    pub(crate) span_ns: f64,
}

impl Default for TimelineState {
    fn default() -> Self {
        Self {
            follow: true,
            filter: String::new(),
            show_threads: false,
            show_children: false,
            start_ns: 0.,
            span_ns: 7e9,
        }
    }
}

impl TimelineState {
    pub(crate) fn clear_filter(&mut self) {
        self.filter.clear();
    }

    pub(crate) fn fit(&mut self, duration_ns: u64) {
        self.start_ns = 0.;
        self.span_ns = (duration_ns as f64 * 1.025).max(1e6);
    }

    pub(crate) fn zoom(&mut self, factor: f64, anchor: f64) {
        let old = self.span_ns;
        self.span_ns = (old * factor).clamp(1_000., 1e16);
        self.start_ns = (self.start_ns + (old - self.span_ns) * anchor).max(0.);
        self.follow = false;
    }

    pub(crate) fn visible_ids(&self, recording: Option<&Recording>) -> Vec<u64> {
        let Some(recording) = recording else {
            return Vec::new();
        };
        let query = self.filter.to_lowercase();
        let pid_filter = self.filter.trim().parse::<u32>().ok();
        let mut ids: Vec<u64> = recording
            .processes
            .values()
            .filter(|p| {
                if let Some(pid) = pid_filter {
                    return (self.show_threads || !p.is_thread)
                        && (p.pid == pid
                            || (self.show_children && Self::is_descendant(p, pid, recording)));
                }
                (self.show_threads || !p.is_thread)
                    && (query.is_empty()
                        || p.name().to_lowercase().contains(&query)
                        || p.pid.to_string().contains(&query)
                        || p.executions
                            .iter()
                            .any(|e| e.arguments.to_lowercase().contains(&query)))
            })
            .map(|p| p.id)
            .collect();
        ids.sort_by_key(|id| (recording.processes[id].start_ns, *id));
        ids
    }

    fn is_descendant(
        process: &fork_all_core::model::Process,
        pid: u32,
        recording: &Recording,
    ) -> bool {
        let mut parent = process.parent;

        while let Some(id) = parent {
            let Some(p) = recording.processes.get(&id) else {
                return false;
            };

            if p.pid == pid {
                return true;
            }

            parent = p.parent;
        }

        false
    }
}
