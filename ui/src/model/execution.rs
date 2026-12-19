use fork_all_core::{
    capture::{CaptureBackend, Message, StraceBackend},
    model::Recording,
    preparation::{self, Preparation},
};
use std::path::{Path, PathBuf};

use super::Model;

impl Model {
    pub(crate) fn start_recording(&mut self) {
        if self.is_busy() {
            return;
        }
        match shell_words::split(&self.controls.command) {
            Ok(args) => self.start(args),
            Err(err) => self.status = err.to_string(),
        }
    }

    pub(crate) fn record(&mut self, args: Vec<String>) {
        if self.is_busy() {
            return;
        }
        self.controls.command = shell_words::join(args.iter().map(String::as_str));
        self.start(args);
    }

    fn start(&mut self, args: Vec<String>) {
        if self.is_busy() {
            return;
        }
        if args.is_empty() {
            self.status = "Enter a command.".into();
            return;
        }
        if !Path::new(&self.controls.cwd).is_dir() {
            self.status = "Working directory does not exist.".into();
            return;
        }
        let commands = self
            .controls
            .before_commands
            .iter()
            .map(|command| shell_words::split(command))
            .collect::<Result<Vec<_>, _>>();
        let commands = match commands {
            Ok(commands) => commands,
            Err(err) => {
                self.status = format!("Invalid run-before command: {err}");
                return;
            }
        };
        self.output.clear();
        if !commands.is_empty() {
            let preparation = Preparation::start(
                commands,
                self.controls.env_vars.clone(),
                PathBuf::from(&self.controls.cwd),
            );
            self.preparation = Some((preparation, args));
            self.status = "Running before commands…".into();
            return;
        }
        self.start_capture(args);
    }

    fn start_capture(&mut self, args: Vec<String>) {
        self.recording = Recording::new(
            self.controls.command.clone(),
            self.controls.cwd.clone(),
            "strace".into(),
        );
        self.recording.before_commands = self.controls.before_commands.clone();
        self.capture = Some(StraceBackend.start(
            args,
            self.controls.env_vars.clone(),
            PathBuf::from(&self.controls.cwd),
        ));
        self.ui.selected = None;
        self.ui.timeline.follow = true;
        self.ui.timeline.fit(self.recording.duration_ns);
        self.status = "Recording…".into();
    }

    pub(crate) fn stop(&mut self) {
        if let Some((preparation, _)) = &self.preparation {
            preparation.stop();
            self.status = "Stopping run-before command…".into();
        }
        if let Some(capture) = &self.capture {
            capture.stop();
            self.status = "Stopping…".into();
        }
    }

    pub(crate) fn poll(&mut self) {
        self.poll_preparation();
        self.poll_capture();
    }

    fn poll_preparation(&mut self) {
        let mut prepared = None;
        if let Some((preparation, _)) = &self.preparation {
            loop {
                match preparation.messages.try_recv() {
                    Ok(preparation::Message::Output(line)) => {
                        Self::append_output(&mut self.output, &line);
                    }
                    Ok(preparation::Message::Finished(result)) => {
                        prepared = Some(if preparation.cancelled() {
                            Err("Run before cancelled".into())
                        } else {
                            result
                        });
                        break;
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        prepared = Some(Err("Run-before worker disconnected".into()));
                        break;
                    }
                }
            }
        }
        if let Some(result) = prepared {
            let (_, args) = self.preparation.take().unwrap();
            match result {
                Ok(()) => self.start_capture(args),
                Err(err) => {
                    self.status = err.clone();
                    Self::append_output(&mut self.output, &format!("{err}\n"));
                }
            }
        }
    }

    fn poll_capture(&mut self) {
        let mut finished = false;
        if let Some(capture) = &self.capture {
            for _ in 0..64 {
                match capture.messages.try_recv() {
                    Ok(Message::Events(events)) => {
                        for event in events {
                            self.recording.apply(event);
                        }
                    }
                    Ok(Message::Output(line)) => {
                        Self::append_output(&mut self.output, &line);
                    }
                    Ok(Message::Finished {
                        success,
                        diagnostics,
                    }) => {
                        self.recording.complete = success;
                        self.recording.diagnostics = diagnostics;
                        self.status = if success {
                            "Recording completed"
                        } else {
                            "Recording ended with warnings or errors"
                        }
                        .into();
                        finished = true;
                        break;
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        finished = true;
                        self.status = "Collector disconnected".into();
                        break;
                    }
                }
            }
        }
        if self.capture.is_some() && self.ui.timeline.follow {
            self.ui.timeline.fit(self.recording.duration_ns);
        }
        if finished {
            self.capture = None;
        }
    }

    fn append_output(output: &mut String, line: &str) {
        output.push_str(line);
        if output.len() > 100_000 {
            let mut i = output.len() - 90_000;
            while !output.is_char_boundary(i) {
                i += 1;
            }
            output.drain(..i);
        }
    }
}
