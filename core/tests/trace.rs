use fork_all_core::{
    model::{Event, ExecutionSettings, Recording},
    parser::Parser,
};

fn record(lines: &[&str]) -> Recording {
    let mut r = Recording::new(
        ExecutionSettings {
            command: "demo".into(),
            cwd: "/tmp".into(),
            ..Default::default()
        },
        "test".into(),
    );
    let mut p = Parser::default();
    for line in lines {
        for e in p.line(line) {
            r.apply(e);
        }
    }
    assert_eq!(p.unparsed, 0);
    r
}
