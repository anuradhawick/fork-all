use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    io::{self, BufReader, BufWriter},
    path::Path,
};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Execution {
    pub at_ns: u64,
    pub executable: String,
    pub arguments: String,
    pub cwd: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FileEvent {
    pub at_ns: u64,
    pub operation: String,
    pub detail: String,
    pub result: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MemorySample {
    pub at_ns: u64,
    pub bytes: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct MemoryRecording {
    pub samples: Vec<MemorySample>,
    pub peak_bytes: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Process {
    pub id: u64,
    pub pid: u32,
    pub parent: Option<u64>,
    pub is_thread: bool,
    pub start_ns: u64,
    pub end_ns: Option<u64>,
    pub exit: Option<String>,
    pub executions: Vec<Execution>,
    pub cwd: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub files: Option<Vec<FileEvent>>,
}

impl Process {
    pub fn name(&self) -> &str {
        self.executions
            .last()
            .map(|e| e.executable.rsplit('/').next().unwrap_or(&e.executable))
            .unwrap_or(if self.is_thread { "thread" } else { "process" })
    }

    pub fn duration(&self, now: u64) -> u64 {
        self.end_ns.unwrap_or(now).saturating_sub(self.start_ns)
    }
}

/// Command configuration, shared by the editable controls and a recording's snapshot.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ExecutionSettings {
    pub command: String,
    #[serde(rename = "initial_cwd")]
    pub cwd: String,
    pub before_commands: Vec<String>,
    pub env_vars: Vec<(String, String)>,
    pub capture_files: bool,
    pub capture_memory: bool,
}

#[derive(Debug, Serialize, Deserialize, Default)]
pub enum Backend {
    #[default]
    Synthetic,
    STrace,
}

impl std::fmt::Display for Backend {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Synthetic => "Synthetic",
            Self::STrace => "STrace",
        })
    }
}

#[derive(Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Recording {
    pub version: u32,
    pub backend: Backend,
    pub execution: ExecutionSettings,
    pub processes: BTreeMap<u64, Process>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memory: Option<MemoryRecording>,
    pub duration_ns: u64,
    pub complete: bool,
    pub diagnostics: Vec<String>,
    #[serde(skip)]
    active: BTreeMap<u32, u64>,
    #[serde(skip)]
    next_id: u64,
}

#[derive(Clone, Debug)]
pub enum Event {
    Memory {
        time: u64,
        bytes: u64,
        peak_bytes: u64,
    },
    Fork {
        time: u64,
        parent: u32,
        child: u32,
        thread: bool,
    },
    Exec {
        time: u64,
        pid: u32,
        path: String,
        args: String,
    },
    Exit {
        time: u64,
        pid: u32,
        status: String,
    },
    File {
        time: u64,
        pid: u32,
        operation: String,
        detail: String,
        result: String,
    },
    Cwd {
        time: u64,
        pid: u32,
        path: String,
    },
    Seen {
        time: u64,
        pid: u32,
    },
}

impl Recording {
    pub fn new(execution: ExecutionSettings, backend: Backend) -> Self {
        let memory = execution.capture_memory.then(MemoryRecording::default);
        Self {
            version: 2,
            backend,
            execution,
            processes: BTreeMap::new(),
            memory,
            duration_ns: 0,
            complete: false,
            diagnostics: vec![],
            active: BTreeMap::new(),
            next_id: 1,
        }
    }

    fn ensure(&mut self, pid: u32, time: u64) -> u64 {
        self.duration_ns = self.duration_ns.max(time);
        if let Some(id) = self.active.get(&pid) {
            let p = self.processes.get_mut(id).unwrap();
            p.start_ns = p.start_ns.min(time);
            return *id;
        }
        let id = self.next_id;
        self.next_id += 1;
        let cwd = if self.processes.is_empty() {
            Some(self.execution.cwd.clone())
        } else {
            None
        };
        self.processes.insert(
            id,
            Process {
                id,
                pid,
                parent: None,
                is_thread: false,
                start_ns: time,
                end_ns: None,
                exit: None,
                executions: vec![],
                cwd,
                files: self.execution.capture_files.then(Vec::new),
            },
        );
        self.active.insert(pid, id);
        id
    }

    pub fn apply(&mut self, event: Event) {
        match event {
            Event::Memory {
                time,
                bytes,
                peak_bytes,
            } => {
                if let Some(memory) = &mut self.memory {
                    self.duration_ns = self.duration_ns.max(time);
                    memory.samples.push(MemorySample { at_ns: time, bytes });
                    memory.peak_bytes = memory.peak_bytes.max(peak_bytes);
                }
            }
            Event::Seen { time, pid } => {
                self.ensure(pid, time);
            }
            Event::Fork {
                time,
                parent,
                child,
                thread,
            } => {
                let parent_id = self.ensure(parent, time);
                // A child can run and exit before the parent's clone return is printed.
                let existing = self.active.get(&child).copied().or_else(|| {
                    self.processes
                        .values()
                        .rev()
                        .find(|p| {
                            p.pid == child
                                && p.parent.is_none()
                                && p.start_ns >= time
                                && p.id != parent_id
                        })
                        .map(|p| p.id)
                });
                let id = existing.unwrap_or_else(|| self.ensure(child, time));
                let inherited = self.processes[&parent_id].cwd.clone();
                let p = self.processes.get_mut(&id).unwrap();
                p.parent = Some(parent_id);
                p.is_thread = thread;
                p.start_ns = p.start_ns.min(time);
                if p.cwd.is_none() {
                    p.cwd = inherited.clone();
                    for e in &mut p.executions {
                        if e.cwd.is_none() {
                            e.cwd = inherited.clone();
                        }
                    }
                }
            }
            Event::Exec {
                time,
                pid,
                path,
                args,
            } => {
                let id = self.ensure(pid, time);
                let p = self.processes.get_mut(&id).unwrap();
                p.executions.push(Execution {
                    at_ns: time,
                    executable: path,
                    arguments: args,
                    cwd: p.cwd.clone(),
                });
            }
            Event::Exit { time, pid, status } => {
                let id = self.ensure(pid, time);
                let p = self.processes.get_mut(&id).unwrap();
                p.end_ns = Some(time.max(p.start_ns));
                p.exit = Some(status);
                self.active.remove(&pid);
            }
            Event::File {
                time,
                pid,
                operation,
                detail,
                result,
            } => {
                let id = self.ensure(pid, time);
                if let Some(files) = &mut self.processes.get_mut(&id).unwrap().files {
                    files.push(FileEvent {
                        at_ns: time,
                        operation,
                        detail,
                        result,
                    });
                }
            }
            Event::Cwd { time, pid, path } => {
                let id = self.ensure(pid, time);
                let p = self.processes.get_mut(&id).unwrap();
                p.cwd = if path.starts_with('/') {
                    Some(path)
                } else {
                    p.cwd
                        .as_ref()
                        .map(|cwd| Path::new(cwd).join(path).to_string_lossy().into_owned())
                };
            }
        }
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        let dir = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let mut temp = tempfile::NamedTempFile::new_in(dir)?;
        {
            let mut writer = BufWriter::new(temp.as_file_mut());
            serde_json::to_writer(&mut writer, self).map_err(io::Error::other)?;
            use std::io::Write;
            writer.flush()?;
        }
        temp.as_file().sync_all()?;
        temp.persist(path).map_err(|e| e.error)?;
        Ok(())
    }

    pub fn load(path: &Path) -> io::Result<Self> {
        let f = std::fs::File::open(path)?;
        let mut r: Self = serde_json::from_reader(BufReader::new(f)).map_err(io::Error::other)?;
        if !matches!(r.version, 1 | 2) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "unsupported recording version",
            ));
        }
        // Version 1 stored file-event arrays on every process and had no capture options.
        if r.version == 1 {
            r.execution.capture_files = true;
            r.version = 2;
        }
        if r.processes.iter().any(|(id, p)| {
            *id != p.id
                || p.parent
                    .is_some_and(|parent| parent == *id || !r.processes.contains_key(&parent))
                || p.end_ns.is_some_and(|end| end < p.start_ns)
        }) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "invalid process data",
            ));
        }
        Ok(r)
    }

    pub fn demo() -> Self {
        let mut r = Self::new(
            ExecutionSettings {
                command: "cargo build --release (synthetic demo)".into(),
                cwd: "/projects/demo".into(),
                capture_files: true,
                capture_memory: true,
                ..Default::default()
            },
            Backend::Synthetic,
        );
        r.apply(Event::Exec {
            time: 0,
            pid: 1000,
            path: "/usr/bin/cargo".into(),
            args: "[\"cargo\", \"build\", \"--release\"]".into(),
        });
        for (pid, start, end, name) in [
            (1001, 100, 2700, "rustc"),
            (1002, 220, 4100, "rustc"),
            (1003, 900, 3500, "rustc"),
            (1004, 2900, 5200, "rustc"),
            (1005, 5200, 5900, "cc"),
            (1006, 5900, 6800, "ld"),
        ] {
            let s = start * 1_000_000;
            let e = end * 1_000_000;
            r.apply(Event::Fork {
                time: s,
                parent: 1000,
                child: pid,
                thread: false,
            });
            r.apply(Event::Exec {
                time: s,
                pid,
                path: format!("/usr/bin/{name}"),
                args: format!("[\"{name}\", \"src/main.rs\"]"),
            });
            r.apply(Event::File {
                time: s + 1000,
                pid,
                operation: "openat".into(),
                detail: "AT_FDCWD, \"src/main.rs\", O_RDONLY".into(),
                result: "3".into(),
            });
            r.apply(Event::Exit {
                time: e,
                pid,
                status: "0".into(),
            });
        }
        r.apply(Event::Exit {
            time: 7_000_000_000,
            pid: 1000,
            status: "0".into(),
        });
        for (index, mib) in [12, 32, 64, 96, 128, 192, 160, 128, 80, 48, 24, 16, 12, 8, 4]
            .into_iter()
            .enumerate()
        {
            r.apply(Event::Memory {
                time: index as u64 * 500_000_000,
                bytes: mib * 1024 * 1024,
                peak_bytes: 192 * 1024 * 1024,
            });
        }
        r.complete = true;
        r
    }
}
