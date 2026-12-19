use std::{
    io::{Read, Seek, SeekFrom},
    os::unix::process::CommandExt,
    path::Path,
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    thread,
    time::Duration,
};

pub enum Message {
    Output(String),
    Finished(Result<(), String>),
}

pub struct Preparation {
    pub messages: Receiver<Message>,
    stop: Arc<AtomicBool>,
}

impl Preparation {
    pub fn start(commands: &[Vec<String>], env_vars: &[(String, String)], cwd: &Path) -> Self {
        let commands = commands
            .iter()
            .map(|args| {
                let (program, arguments) = args.split_first().ok_or("Empty run-before command")?;
                let mut command = Command::new(program);
                command
                    .args(arguments)
                    .envs(env_vars.iter().map(|(key, value)| (key, value)))
                    .current_dir(cwd)
                    .stdin(Stdio::null())
                    .process_group(0);
                Ok(command)
            })
            .collect::<Result<Vec<_>, String>>();
        let (tx, messages) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let worker_stop = stop.clone();
        thread::spawn(move || {
            let result = commands.and_then(|mut commands| run(&mut commands, &worker_stop, &tx));
            let _ = tx.send(Message::Finished(result));
        });
        Self { messages, stop }
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    pub fn cancelled(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }
}

impl Drop for Preparation {
    fn drop(&mut self) {
        self.stop();
    }
}

fn run(commands: &mut [Command], stop: &AtomicBool, tx: &Sender<Message>) -> Result<(), String> {
    for command in commands {
        if stop.load(Ordering::Relaxed) {
            return Err("Run before cancelled".into());
        }
        let display = shell_words::join(
            std::iter::once(command.get_program())
                .chain(command.get_args())
                .map(|arg| arg.to_string_lossy()),
        );
        // A temporary file avoids blocking on full stdout/stderr pipes.
        let mut output = tempfile::tempfile().map_err(|e| e.to_string())?;
        let stderr = output.try_clone().map_err(|e| e.to_string())?;
        let _ = tx.send(Message::Output(format!("[run before] {display}\n")));
        let mut child = command
            .stdout(Stdio::from(output.try_clone().map_err(|e| e.to_string())?))
            .stderr(Stdio::from(stderr))
            .spawn()
            .map_err(|e| format!("Could not run {display}: {e}"))?;
        let status = loop {
            if stop.load(Ordering::Relaxed) {
                // Stop this command and its process group.
                unsafe { libc::kill(-(child.id() as i32), libc::SIGKILL) };
                let _ = child.wait();
                return Err("Run before cancelled".into());
            }
            if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
                break status;
            }
            thread::sleep(Duration::from_millis(25));
        };
        let len = output.seek(SeekFrom::End(0)).map_err(|e| e.to_string())?;
        output
            .seek(SeekFrom::Start(len.saturating_sub(100_000)))
            .map_err(|e| e.to_string())?;
        let mut bytes = Vec::new();
        output
            .take(100_000)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        if !bytes.is_empty() {
            let _ = tx.send(Message::Output(
                String::from_utf8_lossy(&bytes).into_owned(),
            ));
        }
        if !status.success() {
            return Err(format!("Run before failed: {display} ({status})"));
        }
    }
    Ok(())
}
