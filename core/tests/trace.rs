use fork_all_core::{
    model::{Event, Recording},
    parser::Parser,
};

fn record(lines: &[&str]) -> Recording {
    let mut r = Recording::new("demo".into(), "/tmp".into(), "test".into());
    let mut p = Parser::default();
    for line in lines {
        for e in p.line(line) {
            r.apply(e);
        }
    }
    assert_eq!(p.unparsed, 0);
    r
}

#[test]
fn fork_exec_files_exit() {
    let r = record(&[
        "100  1700000000.000000 execve(\"/bin/sh\", [\"sh\"], 0x0) = 0 <0.001>",
        "100  1700000000.001000 clone(child_stack=NULL, flags=SIGCHLD) = 101 <0.0001>",
        "101  1700000000.002000 execve(\"/bin/cc\", [\"cc\", \"a.c\"], 0x0) = 0 <0.001>",
        "101  1700000000.003000 openat(AT_FDCWD, \"a.c\", O_RDONLY) = 3</tmp/a.c> <0.0001>",
        "101  1700000000.005000 +++ exited with 0 +++",
        "100  1700000000.006000 +++ exited with 0 +++",
    ]);
    let child = r.processes.values().find(|p| p.pid == 101).unwrap();
    assert_eq!(child.parent, Some(1));
    assert_eq!(child.name(), "cc");
    assert_eq!(child.cwd.as_deref(), Some("/tmp"));
    assert_eq!(child.files.len(), 1);
    assert_eq!(child.duration(r.duration_ns), 4_000_000);
}

#[test]
fn resumed_clone_child_exits_first() {
    let r = record(&[
        "100  1700000000.000000 execve(\"/bin/sh\", [\"sh\"], 0x0) = 0",
        "100  1700000000.001000 vfork( <unfinished ...>",
        "101  1700000000.002000 execve(\"/bin/true\", [\"true\"], 0x0) = 0",
        "101  1700000000.003000 +++ exited with 0 +++",
        "100  1700000000.004000 <... vfork resumed>) = 101",
    ]);
    assert_eq!(r.processes.len(), 2);
    let child = r.processes.values().find(|p| p.pid == 101).unwrap();
    assert_eq!(child.parent, Some(1));
    assert_eq!(child.end_ns, Some(3_000_000));
}

#[test]
fn pid_reuse_and_thread() {
    let mut r = Recording::new("x".into(), "/tmp".into(), "test".into());
    r.apply(Event::Seen { time: 0, pid: 1 });
    for t in [10, 30] {
        r.apply(Event::Fork {
            time: t,
            parent: 1,
            child: 2,
            thread: true,
        });
        r.apply(Event::Exit {
            time: t + 10,
            pid: 2,
            status: "0".into(),
        });
    }
    assert_eq!(r.processes.len(), 3);
    assert_eq!(r.processes.values().filter(|p| p.is_thread).count(), 2);
}

#[test]
fn persistence() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.fall");
    let mut r = Recording::demo();
    r.before_commands = vec!["make clean".into(), "echo ready".into()];
    r.save(&path).unwrap();
    let loaded = Recording::load(&path).unwrap();
    assert_eq!(loaded.processes.len(), r.processes.len());
    assert_eq!(loaded.duration_ns, r.duration_ns);
    assert_eq!(loaded.before_commands, r.before_commands);

    let mut old = serde_json::to_value(&r).unwrap();
    old.as_object_mut().unwrap().remove("before_commands");
    std::fs::write(&path, serde_json::to_vec(&old).unwrap()).unwrap();
    assert!(Recording::load(&path).unwrap().before_commands.is_empty());
}

#[test]
fn failed_exec_and_chdir() {
    let r = record(&[
        "100  1700000000.000000 execve(\"/does/not/exist\", [\"bad\"], 0x0) = -1 ENOENT (No such file or directory)",
        "100  1700000000.001000 chdir(\"/home\") = 0",
        "100  1700000000.002000 execve(\"/bin/echo\", [\"echo\", \"hello ] world\"], 0x0) = 0",
        "100  1700000000.003000 openat(AT_FDCWD, \"missing\", O_RDONLY) = -1 ENOENT (No such file or directory)",
        "100  1700000000.004000 +++ killed by SIGTERM +++",
    ]);
    let p = &r.processes[&1];
    assert_eq!(p.executions.len(), 1);
    assert_eq!(p.executions[0].cwd.as_deref(), Some("/home"));
    assert!(p.executions[0].arguments.contains("hello ] world"));
    assert!(p.files[0].result.starts_with("-1"));
    assert_eq!(p.exit.as_deref(), Some("SIGTERM"));
}
