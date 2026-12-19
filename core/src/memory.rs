//! Whole-workload memory accounting. The tracer and cgroup keeper stay outside the workload.
use std::{
    fs, io,
    io::Read,
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

pub(crate) struct MemoryCapture {
    pub group: PathBuf,
    unit: String,
    keeper: Child,
}

impl MemoryCapture {
    pub fn start() -> io::Result<Self> {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(io::Error::other)?;
        let unit = format!(
            "fall-memory-{}-{}.service",
            std::process::id(),
            stamp.as_nanos()
        );
        // Holding stdin open keeps the unit alive, including its memory.peak counter.
        // If Fork All exits unexpectedly, EOF stops cat and systemd cleans up the unit.
        let keeper = Command::new("systemd-run")
            .args([
                "--user",
                "--quiet",
                "--collect",
                "--pipe",
                "--service-type=exec",
            ])
            .arg(format!("--unit={unit}"))
            .args([
                "--property=Delegate=memory",
                "--property=TimeoutStopSec=1s",
                "/bin/cat",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()?;
        let mut capture = Self {
            group: PathBuf::new(),
            unit,
            keeper,
        };
        capture.prepare().map_err(|error| io::Error::other(format!(
            "Memory capture needs cgroup v2 memory delegation and a running systemd user manager: {error}"
        )))?;
        Ok(capture)
    }

    fn prepare(&mut self) -> io::Result<()> {
        let deadline = Instant::now() + Duration::from_secs(5);
        let (root, pid) = loop {
            if let Some(status) = self.keeper.try_wait()? {
                let mut detail = String::new();
                if let Some(mut stderr) = self.keeper.stderr.take() {
                    stderr.read_to_string(&mut detail)?;
                }
                return Err(io::Error::other(format!(
                    "systemd-run ended with {status}: {}",
                    detail.trim()
                )));
            }
            let output = Command::new("systemctl")
                .args([
                    "--user",
                    "show",
                    "--property=ControlGroup",
                    "--property=MainPID",
                ])
                .arg(&self.unit)
                .output()?;
            let properties = String::from_utf8_lossy(&output.stdout);
            let mut group = None;
            let mut pid = None;
            for line in properties.lines() {
                if let Some(path) = line
                    .strip_prefix("ControlGroup=")
                    .filter(|p| p.starts_with('/'))
                {
                    group = Some(Path::new("/sys/fs/cgroup").join(path.trim_start_matches('/')));
                }
                if let Some(value) = line.strip_prefix("MainPID=") {
                    pid = value.parse::<u32>().ok().filter(|pid| *pid != 0);
                }
            }
            if let (Some(group), Some(pid)) = (group, pid) {
                break (group, pid);
            }
            if Instant::now() >= deadline {
                return Err(io::Error::other("timed out creating the memory cgroup"));
            }
            thread::sleep(Duration::from_millis(25));
        };

        // A controller's parent must be empty. Keep cat in a sibling of the workload.
        let supervisor = root.join("supervisor");
        fs::create_dir(&supervisor)?;
        fs::write(supervisor.join("cgroup.procs"), pid.to_string())?;
        fs::write(root.join("cgroup.subtree_control"), "+memory")?;
        self.group = root.join("workload");
        fs::create_dir(&self.group)?;
        self.read()?;
        Ok(())
    }

    pub fn read(&self) -> io::Result<(u64, u64)> {
        Ok((
            read_bytes(&self.group.join("memory.current"))?,
            read_bytes(&self.group.join("memory.peak"))?,
        ))
    }

    pub fn populated(&self) -> io::Result<bool> {
        Ok(fs::read_to_string(self.group.join("cgroup.events"))?
            .lines()
            .any(|line| line == "populated 1"))
    }

    pub fn kill(&self) {
        if !self.group.as_os_str().is_empty() {
            let _ = fs::write(self.group.join("cgroup.kill"), "1");
        }
    }
}

impl Drop for MemoryCapture {
    fn drop(&mut self) {
        self.kill();
        self.keeper.stdin.take();
        let _ = Command::new("systemctl")
            .args(["--user", "stop", &self.unit])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let _ = self.keeper.wait();
    }
}

fn read_bytes(path: &Path) -> io::Result<u64> {
    fs::read_to_string(path)?
        .trim()
        .parse()
        .map_err(io::Error::other)
}

/// Internal launcher: enter the workload cgroup, then replace this process with the command.
pub fn exec_workload(group: &Path, args: &[String]) -> io::Result<()> {
    let (program, arguments) = args
        .split_first()
        .ok_or_else(|| io::Error::other("empty command"))?;
    fs::write(group.join("cgroup.procs"), "0")?;
    Err(Command::new(program).args(arguments).exec())
}
