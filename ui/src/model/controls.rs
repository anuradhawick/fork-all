use fork_all_core::model::ExecutionSettings;
use std::path::PathBuf;

use super::Model;

pub struct Controls {
    pub execution: ExecutionSettings,
    pub env_var_input: String,
    pub before_command_input: String,
}

impl Default for Controls {
    fn default() -> Self {
        Self {
            execution: ExecutionSettings {
                cwd: std::env::current_dir()
                    .unwrap_or_else(|_| PathBuf::from("."))
                    .display()
                    .to_string(),
                ..Default::default()
            },
            env_var_input: String::new(),
            before_command_input: String::new(),
        }
    }
}

impl Controls {
    pub fn clear_execution(&mut self) {
        self.execution.command.clear();
        self.execution.before_commands.clear();
        self.execution.env_vars.clear();
        self.execution.capture_files = false;
        self.execution.capture_memory = false;
        self.before_command_input.clear();
        self.env_var_input.clear();
    }

    pub fn load_example(&mut self) {
        self.execution.command = "cargo build --release".into();
        self.execution.capture_files = true;
        self.execution.capture_memory = true;
        self.execution.before_commands = vec!["pwd".into(), "cargo --version".into()];
        self.execution.env_vars = vec![
            ("DEBUG".into(), "1".into()),
            ("RUST_BACKTRACE".into(), "1".into()),
        ];
        self.before_command_input.clear();
        self.env_var_input.clear();
    }
}

impl Model {
    pub(crate) fn add_before_command(&mut self) {
        if self.is_busy() {
            return;
        }
        let command = self.controls.before_command_input.trim();
        match shell_words::split(command) {
            Ok(args) if args.first().is_some_and(|program| !program.is_empty()) => {
                self.controls
                    .execution
                    .before_commands
                    .push(command.to_owned());
                self.controls.before_command_input.clear();
                self.status = "Run-before command added".into();
            }
            Ok(_) => self.status = "Enter a run-before command.".into(),
            Err(err) => self.status = format!("Invalid run-before command: {err}"),
        }
    }

    pub(crate) fn add_env_var(&mut self) {
        if self.is_busy() {
            return;
        }
        let Some((key, value)) = self.controls.env_var_input.split_once('=') else {
            self.status = "Enter an environment variable as NAME=value.".into();
            return;
        };

        let key = key.trim();
        if let Some((_, existing_value)) = self
            .controls
            .execution
            .env_vars
            .iter_mut()
            .find(|(name, _)| name == key)
        {
            *existing_value = value.to_owned();
        } else {
            self.controls
                .execution
                .env_vars
                .push((key.to_owned(), value.to_owned()));
        }

        self.controls.env_var_input.clear();
    }

    pub(crate) fn remove_before_command(&mut self, index: usize) {
        if !self.is_busy() {
            self.controls.execution.before_commands.remove(index);
        }
    }

    pub(crate) fn remove_env_var(&mut self, index: usize) {
        if !self.is_busy() {
            self.controls.execution.env_vars.remove(index);
        }
    }
}
