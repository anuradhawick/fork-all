use crate::{
    app::{self, App},
    desktop,
};
use clap::{Args, Parser, Subcommand};
use fork_all_core::{
    capture::{CaptureBackend, Message, StraceBackend},
    model::{Backend, ExecutionSettings, Recording},
};
use std::path::{Path, PathBuf};

#[derive(Parser)]
#[command(
    name = "fall",
    version,
    about = "Fork All — native Linux build profiler"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Args)]
struct CaptureOptions {
    /// Include observed filesystem operations
    #[arg(long)]
    files: bool,
    /// Sample whole-workload cgroup memory (requires a systemd user manager)
    #[arg(long)]
    memory: bool,
}

#[derive(Subcommand)]
enum Command {
    /// Open the GUI and record a command and its descendants
    Record {
        #[command(flatten)]
        options: CaptureOptions,
        #[arg(required = true, trailing_var_arg = true, value_name = "COMMAND")]
        command: Vec<String>,
    },
    /// Open a .fall recording in the GUI
    Open { file: PathBuf },
    /// Record a command without opening a window
    Capture {
        #[command(flatten)]
        options: CaptureOptions,
        #[arg(short, long, value_name = "FILE")]
        output: PathBuf,
        #[arg(required = true, trailing_var_arg = true, value_name = "COMMAND")]
        command: Vec<String>,
    },
    /// Install a per-user application launcher and dock icon
    InstallDesktop,
    #[command(name = "__memory-child", hide = true)]
    MemoryChild {
        group: PathBuf,
        #[arg(required = true, trailing_var_arg = true)]
        command: Vec<String>,
    },
}

pub fn run() -> eframe::Result<()> {
    let app = match Cli::parse().command {
        None => App::new(),
        Some(Command::Record { command, options }) => {
            let mut app = App::new();
            app.record(&command, options.files, options.memory);
            app
        }
        Some(Command::Open { file }) => {
            let mut app = App::new();
            app.open_recording(&file);
            app
        }
        Some(Command::Capture {
            output,
            command,
            options,
        }) => std::process::exit(capture(&output, &command, options)),
        Some(Command::InstallDesktop) => {
            if let Err(err) = desktop::install() {
                eprintln!("Desktop installation failed: {err}");
                std::process::exit(1);
            }
            return Ok(());
        }
        Some(Command::MemoryChild { group, command }) => {
            if let Err(error) = fork_all_core::memory::exec_workload(&group, &command) {
                eprintln!("Could not start memory-captured command: {error}");
            }
            std::process::exit(1);
        }
    };
    app::run(app)
}

fn capture(output: &Path, command: &[String], options: CaptureOptions) -> i32 {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let mut recording = Recording::new(
        ExecutionSettings {
            command: shell_words::join(command.iter().map(String::as_str)),
            cwd: cwd.display().to_string(),
            capture_files: options.files,
            capture_memory: options.memory,
            ..Default::default()
        },
        Backend::STrace,
    );
    let capture = StraceBackend.start(command, &recording.execution);
    let mut success = false;
    while let Ok(message) = capture.messages.recv() {
        match message {
            Message::Events(events) => {
                for event in events {
                    recording.apply(event);
                }
            }
            Message::Output(line) => eprint!("{line}"),
            Message::Finished {
                success: ok,
                diagnostics,
            } => {
                success = ok;
                recording.complete = ok;
                recording.diagnostics = diagnostics;
                break;
            }
        }
    }
    for note in &recording.diagnostics {
        eprintln!("{note}");
    }
    if let Err(err) = recording.save(output) {
        eprintln!("Save failed: {err}");
        return 2;
    }
    eprintln!(
        "Saved {} tasks to {}",
        recording.processes.len(),
        output.display()
    );
    if success { 0 } else { 1 }
}
