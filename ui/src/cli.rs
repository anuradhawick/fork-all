use crate::{
    app::{self, App},
    desktop,
};
use clap::{Parser, Subcommand};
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

#[derive(Subcommand)]
enum Command {
    /// Open the GUI and record a command and its descendants
    Record {
        #[arg(required = true, trailing_var_arg = true, value_name = "COMMAND")]
        command: Vec<String>,
    },
    /// Open a .fall recording in the GUI
    Open { file: PathBuf },
    /// Record a command without opening a window
    Capture {
        #[arg(short, long, value_name = "FILE")]
        output: PathBuf,
        #[arg(required = true, trailing_var_arg = true, value_name = "COMMAND")]
        command: Vec<String>,
    },
    /// Install a per-user application launcher and dock icon
    InstallDesktop,
}

pub fn run() -> eframe::Result<()> {
    let app = match Cli::parse().command {
        None => App::new(),
        Some(Command::Record { command }) => {
            let mut app = App::new();
            app.record(&command);
            app
        }
        Some(Command::Open { file }) => {
            let mut app = App::new();
            app.open_recording(&file);
            app
        }
        Some(Command::Capture { output, command }) => {
            std::process::exit(capture(&output, &command))
        }
        Some(Command::InstallDesktop) => {
            if let Err(err) = desktop::install() {
                eprintln!("Desktop installation failed: {err}");
                std::process::exit(1);
            }
            return Ok(());
        }
    };
    app::run(app)
}

fn capture(output: &Path, command: &[String]) -> i32 {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let mut recording = Recording::new(
        ExecutionSettings {
            command: shell_words::join(command.iter().map(String::as_str)),
            cwd: cwd.display().to_string(),
            ..Default::default()
        },
        Backend::STrace,
    );
    let capture = StraceBackend.start(command, &[], &cwd);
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
