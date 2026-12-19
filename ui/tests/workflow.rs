//! Tests the full CLI, collector, parser and storage pipeline without ptrace privileges.
use fork_all_core::model::Recording;
use std::{fs, os::unix::fs::PermissionsExt, process::Command};
