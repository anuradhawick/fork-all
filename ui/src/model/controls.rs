use std::path::PathBuf;

use super::Model;

pub struct Controls {
    pub command: String,
    pub env_var_input: String,
    pub before_command_input: String,
    pub before_commands: Vec<String>,
    pub env_vars: Vec<(String, String)>,
    pub cwd: String,
    pub file_path: String,
}

impl Default for Controls {
    fn default() -> Self {
        Self {
            command: String::new(),
            env_var_input: String::new(),
            before_command_input: String::new(),
            before_commands: Vec::new(),
            env_vars: Vec::new(),
            cwd: std::env::current_dir()
                .unwrap_or_else(|_| PathBuf::from("."))
                .display()
                .to_string(),
            file_path: "build.fall".into(),
        }
    }
}

impl Controls {
    pub fn clear_execution(&mut self) {
        self.command.clear();
        self.before_commands.clear();
        self.env_vars.clear();
        self.before_command_input.clear();
        self.env_var_input.clear();
    }

    pub fn load_example(&mut self) {
        self.command = "cargo build --release".into();
        self.before_commands = vec!["pwd".into(), "cargo --version".into()];
        self.env_vars = vec![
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
                self.controls.before_commands.push(command.to_owned());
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
            .env_vars
            .iter_mut()
            .find(|(name, _)| name == key)
        {
            *existing_value = value.to_owned();
        } else {
            self.controls
                .env_vars
                .push((key.to_owned(), value.to_owned()));
        }

        self.controls.env_var_input.clear();
    }

    pub(crate) fn remove_before_command(&mut self, index: usize) {
        if !self.is_busy() {
            self.controls.before_commands.remove(index);
        }
    }

    pub(crate) fn remove_env_var(&mut self, index: usize) {
        if !self.is_busy() {
            self.controls.env_vars.remove(index);
        }
    }
}
