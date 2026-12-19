use crate::{model::Event, parser::Parser};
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
    time::Duration,
};

pub enum Message {
    Events(Vec<Event>),
    Output(String),
    Finished {
        success: bool,
        diagnostics: Vec<String>,
    },
}

pub trait CaptureBackend {
    fn start(&self, args: &[String], env_vars: &[(String, String)], cwd: &Path) -> Capture;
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
    fn start(&self, args: &[String], env_vars: &[(String, String)], cwd: &Path) -> Capture {
        let (tx, messages) = mpsc::sync_channel(128);
        let stop = Arc::new(AtomicBool::new(false));
        let worker_stop = stop.clone();
        let command = prepare_command(args, env_vars, cwd);
        thread::spawn(move || {
            let result = command.and_then(|(command, temp)| run(command, temp, &worker_stop, &tx));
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
    env_vars: &[(String, String)],
    cwd: &Path,
) -> std::io::Result<(Command, tempfile::NamedTempFile)> {
    if args.is_empty() {
        return Err(std::io::Error::other("empty command"));
    }
    let temp = tempfile::NamedTempFile::new()?;
    let mut command = Command::new("strace");
    command
        .args([
            "-f",
            "-ttt",
            "-T",
            "-s",
            "4096",
            "-y",
            "-e",
            "trace=%process,%file",
            "-o",
        ])
        .arg(temp.path())
        .arg("--")
        .args(args)
        .current_dir(cwd)
        .envs(env_vars.iter().map(|(key, value)| (key, value)))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0);
    Ok((command, temp))
}

fn run(
    mut command: Command,
    temp: tempfile::NamedTempFile,
    stop: &AtomicBool,
    tx: &SyncSender<Message>,
) -> std::io::Result<()> {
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
    let mut file = std::fs::File::open(temp.path())?;
    let mut parser = Parser::default();
    let mut pending = Vec::new();
    let mut cancelled = false;
    let mut disconnected = false;
    let status = loop {
        if stop.load(Ordering::Relaxed) && !cancelled {
            cancelled = true;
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
            unsafe {
                libc::kill(-(child.id() as i32), libc::SIGKILL);
            }
            let _ = child.wait();
            return Ok(());
        }
        if let Some(status) = status
            && n == 0
        {
            break status;
        }
        if n == 0 {
            thread::sleep(Duration::from_millis(15));
        }
    };
    let mut notes = vec!["strace timestamps use wall time (microsecond precision); process/file capture is best-effort.".into(),
        "Capture includes syscall arguments, not complete resolved filesystem access or per-process output.".into()];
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
