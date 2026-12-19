use crate::{
    memory::MemoryCapture,
    model::{Event, ExecutionSettings},
    parser::Parser,
};
use std::os::unix::process::CommandExt;
use std::{
    io::{BufRead, BufReader, Read},
    path::Path,
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender},
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const MEMORY_SAMPLE_INTERVAL: Duration = Duration::from_millis(10);

pub enum Message {
    Events(Vec<Event>),
    Output(String),
    Finished {
        success: bool,
        diagnostics: Vec<String>,
    },
}

pub trait CaptureBackend {
    fn start(&self, args: &[String], settings: &ExecutionSettings) -> Capture;
}

pub struct StraceBackend;

pub struct Capture {
    pub messages: Receiver<Message>,
    stop: Arc<AtomicBool>,
}

impl Capture {
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        self.stop();
    }
}

impl CaptureBackend for StraceBackend {
    fn start(&self, args: &[String], settings: &ExecutionSettings) -> Capture {
        let (tx, messages) = mpsc::sync_channel(128);
        let stop = Arc::new(AtomicBool::new(false));
        let worker_stop = stop.clone();
        let args = args.to_vec();
        let settings = settings.clone();
        thread::spawn(move || {
            let result = (|| {
                let memory = settings
                    .capture_memory
                    .then(MemoryCapture::start)
                    .transpose()?;
                if worker_stop.load(Ordering::Relaxed) {
                    return Err(std::io::Error::other("Recording cancelled"));
                }
                let (command, temp) = prepare_command(&args, &settings, memory.as_ref())?;
                run(command, temp, memory, &worker_stop, &tx)
            })();
            if let Err(err) = result {
                let _ = tx.send(Message::Finished {
                    success: false,
                    diagnostics: vec![err.to_string()],
                });
            }
        });
        Capture { messages, stop }
    }
}

fn output<R: Read + Send + 'static>(reader: R, tx: SyncSender<Message>, label: &'static str) {
    thread::spawn(move || {
        let mut reader = BufReader::new(reader);
        let mut buf = Vec::new();
        while let Ok(n) = reader.read_until(b'\n', &mut buf) {
            if n == 0 {
                break;
            }
            let _ = tx.try_send(Message::Output(format!(
                "{label}{}",
                String::from_utf8_lossy(&buf)
            )));
            buf.clear();
        }
    });
}

fn prepare_command(
    args: &[String],
    settings: &ExecutionSettings,
    memory: Option<&MemoryCapture>,
) -> std::io::Result<(Command, tempfile::NamedTempFile)> {
    if args.is_empty() {
        return Err(std::io::Error::other("empty command"));
    }
    let temp = tempfile::NamedTempFile::new()?;
    let mut command = Command::new("strace");
    let filter = if settings.capture_files {
        "trace=%process,%file"
    } else {
        "trace=%process,chdir,fchdir"
    };
    command
        .args([
            "--seccomp-bpf",
            "-f",
            "-ttt",
            "-T",
            "-s",
            "4096",
            "-y",
            "-e",
            filter,
            "-o",
        ])
        .arg(temp.path())
        .arg("--");
    if let Some(memory) = memory {
        command
            .arg(std::env::current_exe()?)
            .arg("__memory-child")
            .arg(&memory.group)
            .arg("--");
    }
    command
        .args(args)
        .current_dir(Path::new(&settings.cwd))
        .envs(settings.env_vars.iter().map(|(key, value)| (key, value)))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0);
    Ok((command, temp))
}

fn run(
    mut command: Command,
    temp: tempfile::NamedTempFile,
    memory: Option<MemoryCapture>,
    stop: &AtomicBool,
    tx: &SyncSender<Message>,
) -> std::io::Result<()> {
    // Read the real baseline before starting the command, without waiting for trace output.
    if let Some(memory) = &memory {
        record_memory(memory, 0, tx)?;
    }
    let mut child = command.spawn().map_err(|e| {
        std::io::Error::other(format!(
            "unable to start strace: {e}; install strace and check ptrace permissions"
        ))
    })?;
    if let Some(stdout) = child.stdout.take() {
        output(stdout, tx.clone(), "");
    }
    if let Some(stderr) = child.stderr.take() {
        output(stderr, tx.clone(), "[stderr] ");
    }
    let result = collect(&mut child, &temp, memory.as_ref(), stop, tx);
    if result.is_err() {
        if let Some(memory) = &memory {
            memory.kill();
        }
        unsafe { libc::kill(-(child.id() as i32), libc::SIGKILL) };
        let _ = child.wait();
    }
    result
}

fn collect(
    child: &mut std::process::Child,
    temp: &tempfile::NamedTempFile,
    memory: Option<&MemoryCapture>,
    stop: &AtomicBool,
    tx: &SyncSender<Message>,
) -> std::io::Result<()> {
    let mut file = std::fs::File::open(temp.path())?;
    let mut parser = Parser::default();
    let mut pending = Vec::new();
    let mut cancelled = false;
    let mut disconnected = false;
    let mut next_memory_sample = Instant::now();
    let status = loop {
        if stop.load(Ordering::Relaxed) && !cancelled {
            cancelled = true;
            if let Some(memory) = memory {
                memory.kill();
            }
            // Dedicated process group. Processes that escape the group may survive.
            unsafe {
                libc::kill(-(child.id() as i32), libc::SIGKILL);
            }
        }
        let status = child.try_wait()?;
        let mut chunk = [0u8; 65536];
        let n = file.read(&mut chunk)?;
        pending.extend_from_slice(&chunk[..n]);
        let end = pending
            .iter()
            .rposition(|&b| b == b'\n')
            .map(|p| p + 1)
            .unwrap_or(0);
        if end > 0 {
            let mut events = Vec::new();
            for line in String::from_utf8_lossy(&pending[..end]).lines() {
                events.extend(parser.line(line));
            }
            pending.drain(..end);
            if !events.is_empty() && tx.send(Message::Events(events)).is_err() {
                disconnected = true;
            }
        }
        if disconnected {
            if let Some(memory) = memory {
                memory.kill();
            }
            unsafe {
                libc::kill(-(child.id() as i32), libc::SIGKILL);
            }
            let _ = child.wait();
            return Ok(());
        }
        if let Some(memory) = memory
            && Instant::now() >= next_memory_sample
        {
            sample_memory(memory, &parser, tx)?;
            next_memory_sample = Instant::now() + MEMORY_SAMPLE_INTERVAL;
        }
        if let Some(status) = status
            && n == 0
            && memory
                .map(|m| m.populated())
                .transpose()?
                .is_none_or(|live| !live)
        {
            if let Some(memory) = memory {
                sample_memory(memory, &parser, tx)?;
            }
            break status;
        }
        if n == 0 {
            let mut delay = Duration::from_millis(15);
            if memory.is_some() {
                delay = delay.min(next_memory_sample.saturating_duration_since(Instant::now()));
            }
            thread::sleep(delay);
        }
    };
    let mut notes = vec![
        "strace timestamps use wall time (microsecond precision); capture is best-effort.".into(),
    ];
    if cancelled {
        notes.push(
            "Recording cancelled; descendants that escaped the original process group may survive."
                .into(),
        );
    }
    if parser.unparsed > 0 {
        notes.push(format!("{} unparsed trace lines", parser.unparsed));
    }
    if parser.unfinished() > 0 || !pending.is_empty() {
        notes.push("Trace ended with unfinished records.".into());
    }
    if !status.success() {
        notes.push(format!(
            "traced command or strace ended with {status}; inspect output."
        ));
    }
    let _ = tx.send(Message::Finished {
        success: status.success() && !cancelled,
        diagnostics: notes,
    });
    Ok(())
}

fn sample_memory(
    memory: &MemoryCapture,
    parser: &Parser,
    tx: &SyncSender<Message>,
) -> std::io::Result<()> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(std::io::Error::other)?;
    if let Some(time) = parser.relative_time(now.as_nanos().min(u64::MAX as u128) as u64) {
        record_memory(memory, time, tx)?;
    }
    Ok(())
}

fn record_memory(
    memory: &MemoryCapture,
    time: u64,
    tx: &SyncSender<Message>,
) -> std::io::Result<()> {
    let (bytes, peak_bytes) = memory.read()?;
    tx.send(Message::Events(vec![Event::Memory {
        time,
        bytes,
        peak_bytes,
    }]))
    .map_err(|_| std::io::Error::other("recording receiver disconnected"))
}
