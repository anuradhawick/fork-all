//! Parser for strace -f -ttt -T -s 4096 -y -o FILE.
use crate::model::Event;
use std::collections::HashMap;

#[derive(Default)]
pub struct Parser {
    origin: Option<u64>,
    pending: HashMap<u32, (u64, String)>,
    pub unparsed: u64,
}

fn epoch_ns(s: &str) -> Option<u64> {
    let (seconds, fraction) = s.split_once('.')?;
    let sec = seconds.parse::<u64>().ok()?;
    if fraction.len() > 9 || fraction.is_empty() {
        return None;
    }
    let frac = fraction.parse::<u64>().ok()? * 10u64.pow(9 - fraction.len() as u32);
    sec.checked_mul(1_000_000_000)?.checked_add(frac)
}

fn quoted(s: &str) -> Option<(String, &str)> {
    let start = s.find('"')?;
    let mut escaped = false;
    for (offset, c) in s[start + 1..].char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if c == '\\' {
            escaped = true;
            continue;
        }
        if c == '"' {
            return Some((
                s[start + 1..start + 1 + offset].to_owned(),
                &s[start + offset + 2..],
            ));
        }
    }
    None
}

fn array_text(s: &str) -> String {
    let Some(start) = s.find('[') else {
        return s.trim().to_owned();
    };
    let mut in_quote = false;
    let mut escaped = false;
    for (idx, c) in s[start..].char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if in_quote && c == '\\' {
            escaped = true;
            continue;
        }
        if c == '"' {
            in_quote = !in_quote;
        }
        if c == ']' && !in_quote {
            return s[start..=start + idx].to_owned();
        }
    }
    s[start..].to_owned()
}

impl Parser {
    pub fn relative_time(&self, timestamp_ns: u64) -> Option<u64> {
        self.origin
            .map(|origin| timestamp_ns.saturating_sub(origin))
    }

    pub fn unfinished(&self) -> usize {
        self.pending.len()
    }

    pub fn line(&mut self, line: &str) -> Vec<Event> {
        let line = line.trim();
        if line.is_empty() {
            return vec![];
        }
        let Some((pid, rest)) = line.split_once(char::is_whitespace) else {
            self.unparsed += 1;
            return vec![];
        };
        let Ok(pid) = pid.parse::<u32>() else {
            self.unparsed += 1;
            return vec![];
        };
        let Some((stamp, body)) = rest.trim_start().split_once(char::is_whitespace) else {
            self.unparsed += 1;
            return vec![];
        };
        let Some(abs) = epoch_ns(stamp) else {
            self.unparsed += 1;
            return vec![];
        };
        let origin = *self.origin.get_or_insert(abs);
        let now = abs.saturating_sub(origin);
        let body = body.trim();
        if let Some(status) = body
            .strip_prefix("+++ exited with ")
            .and_then(|s| s.strip_suffix(" +++"))
        {
            self.pending.remove(&pid);
            return vec![Event::Exit {
                time: now,
                pid,
                status: status.into(),
            }];
        }
        if let Some(status) = body
            .strip_prefix("+++ killed by ")
            .and_then(|s| s.strip_suffix(" +++"))
        {
            self.pending.remove(&pid);
            return vec![Event::Exit {
                time: now,
                pid,
                status: status.into(),
            }];
        }
        if body.starts_with("--- ") || body.starts_with("strace:") || body.starts_with("+++ ") {
            return vec![Event::Seen { time: now, pid }];
        }
        if let Some(first) = body.strip_suffix("<unfinished ...>") {
            self.pending.insert(pid, (now, first.trim_end().into()));
            return vec![Event::Seen { time: now, pid }];
        }
        let (time, call) = if body.starts_with("<... ") {
            let Some((_, rest)) = body.split_once(" resumed>") else {
                self.unparsed += 1;
                return vec![];
            };
            let Some((start, first)) = self.pending.remove(&pid) else {
                self.unparsed += 1;
                return vec![];
            };
            (start, format!("{first}{rest}"))
        } else {
            (now, body.to_owned())
        };
        let Some((name, tail)) = call.split_once('(') else {
            self.unparsed += 1;
            return vec![Event::Seen { time: now, pid }];
        };
        let Some((args, result)) = tail.rsplit_once(") = ") else {
            // exit_group and certain interrupted calls do not have conventional results.
            return vec![Event::Seen { time: now, pid }];
        };
        let result = result.rsplit_once(" <").map(|(r, _)| r).unwrap_or(result);
        let success = !result.starts_with("-1") && !result.starts_with('?');
        let mut events = vec![Event::Seen { time: now, pid }];
        match name {
            "clone" | "clone3" | "fork" | "vfork" => {
                if let Ok(child) = result
                    .split_whitespace()
                    .next()
                    .unwrap_or("")
                    .parse::<u32>()
                    && child != 0
                {
                    events.push(Event::Fork {
                        time,
                        parent: pid,
                        child,
                        thread: args.contains("CLONE_THREAD"),
                    });
                }
            }
            "execve" | "execveat" if success => {
                if let Some((path, rest)) = quoted(args) {
                    events.push(Event::Exec {
                        time,
                        pid,
                        path,
                        args: array_text(rest),
                    });
                }
            }
            "chdir" if success => {
                if let Some((path, _)) = quoted(args) {
                    events.push(Event::Cwd { time, pid, path });
                }
            }
            "fchdir" if success => {
                if let Some((_, path)) = args.split_once('<')
                    && let Some(path) = path.strip_suffix('>')
                {
                    events.push(Event::Cwd {
                        time,
                        pid,
                        path: path.into(),
                    });
                }
            }
            "wait4" | "waitid" | "exit" | "exit_group" | "getpid" | "getppid" | "execve"
            | "execveat" | "kill" | "tkill" | "tgkill" => {}
            _ => events.push(Event::File {
                time,
                pid,
                operation: name.into(),
                detail: args.into(),
                result: result.into(),
            }),
        }
        events
    }
}
