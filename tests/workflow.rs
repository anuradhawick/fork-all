//! Tests the full CLI, collector, parser and storage pipeline without ptrace privileges.
use std::{fs, os::unix::fs::PermissionsExt, process::Command};
use fork_all::model::Recording;

#[test]
fn headless_capture_with_fixture_collector() {
    let dir = tempfile::tempdir().unwrap();
    let stub = dir.path().join("strace");
    fs::write(
        &stub,
        r#"#!/bin/sh
while [ "$#" -gt 0 ]; do
  if [ "$1" = "-o" ]; then shift; trace=$1; break; fi
  shift
done
printf '%s\n' \
 '200 1700000000.000000 execve("/bin/true", ["true"], 0x0) = 0' \
 '200 1700000000.001000 openat(AT_FDCWD, "/etc/ld.so.cache", O_RDONLY) = 3' \
 '200 1700000000.002000 +++ exited with 0 +++' > "$trace"
"#,
    )
    .unwrap();
    fs::set_permissions(&stub, fs::Permissions::from_mode(0o755)).unwrap();
    let recording = dir.path().join("test.forktrace");
    let path = format!(
        "{}:{}",
        dir.path().display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let result = Command::new(env!("CARGO_BIN_EXE_fork-all"))
        .args(["capture", "-o"])
        .arg(&recording)
        .args(["--", "/bin/true"])
        .env("PATH", path)
        .env("TMPDIR", dir.path())
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let recording = Recording::load(&recording).unwrap();
    assert!(recording.complete);
    assert_eq!(recording.processes.len(), 1);
    assert_eq!(recording.processes[&1].name(), "true");
    assert_eq!(recording.processes[&1].files.len(), 1);
    assert_eq!(recording.duration_ns, 2_000_000);
}
