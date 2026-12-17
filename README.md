# ForkAll — Linux profiler prototype

A native Rust/egui desktop build profiler. This **first milestone** implements a live strace-backed collector, an event model, a zoomable virtualized timeline, process inspection, filesystem syscall events, and save/open of versioned JSON recordings.

## Build and run

Linux with Rust 1.90+ and strace. On Debian/Ubuntu:

    sudo apt install build-essential pkg-config libx11-dev libxkbcommon-dev libwayland-dev libgl1-mesa-dev strace
    cargo run --release

The app starts with a clearly labeled synthetic demonstration. Enter a command and a working directory, then click Record. Command parsing is shell-style argument splitting, not shell execution; use `sh -c '...'` explicitly for shell pipelines.

    cargo run --release -- record -- cargo build --release
    cargo run --release -- open build.forktrace
    cargo run --release -- capture -o build.forktrace -- cargo build --release
    cargo test

Timeline: click to inspect, drag horizontally to pan, Ctrl+scroll to zoom, Fit to reset. Click Output / diagnostics to inspect capture errors. Save and Open use the supplied recording path. Recordings contain command arguments and paths; inspect them before sharing.

## Architecture

- `model.rs`: normalized process/task identity, execution records, filesystem events, JSON recording format.
- `parser.rs`: strace interleaved and unfinished/resumed syscall parsing.
- `capture.rs`: backend interface; background strace collector and cancellation.
- `main.rs`: eframe/egui interface.
- `tests/trace.rs`: fixture-based parser, process identity and persistence tests.

## Current limitations

This is not full parity. strace is the compatibility backend, with higher overhead and wall-clock microsecond timestamps; no eBPF collector yet. File tracking is syscall-level and best-effort. CWD inheritance is approximate and may be unknown; paths and arguments are trace strings, not guaranteed complete or losslessly decoded. The GUI retains the event model in memory, JSON save/load are synchronous, and large recordings are not yet benchmarked. Capture of task creation and exit is best-effort, with no reliable kernel loss accounting. Command output is aggregated and bounded; not attributed to individual processes. Stop kills the original process group; descendants escaping the group may survive. The tested backend requires ptrace permission. No CPU usage, dependencies or critical-path estimation yet.

## Next

1. Implement Aya eBPF lifecycle capture and monotonic timing as a second backend.
2. Add controlled benchmark fixtures and compare process-only and detailed capture overhead.
3. Implement indexed, asynchronous SQLite storage and robust file path resolution.
4. Add precise live measurement, hierarchy collapse, search, CPU utilization and recording comparison.

## License

Licensed under the GNU General Public License, version 3 (GPL-3.0-only). See [LICENSE](LICENSE).
