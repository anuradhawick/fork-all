<p align="center">
  <img src="ui/assets/fork-all.png" width="160" height="160" alt="A fork stuck in a peach — the Fork All icon">
</p>
<h1 align="center">Fork All</h1>
<p align="center">See what your build is actually doing.</p>
<p align="center"><b>Linux · Rust + egui · GPLv3</b></p>

Fork All is a native Linux build profiler. Run a command, watch its descendant processes on a timeline, and inspect the executable, arguments, working directory, exit status, and filesystem operations behind each task. No changes to your build scripts required.

The app is **Fork All**, the executable is **`fall`**, and recordings use **`.fall`**. The peach is intentional.

> **Early prototype.** Capture currently uses `strace`, which changes workload timing. eBPF capture, overhead benchmarks, and large-recording performance work are still ahead.

## What you can do

- Record a command and its descendant processes live.
- Pan and zoom through process lifetimes, with parent relationships shown by indentation.
- Filter by executable name, PID, or captured arguments; optionally show threads.
- Inspect execution history, working directories, exit statuses, and optionally filesystem syscalls.
- Optionally record whole-workload memory usage and its kernel-recorded peak.
- Save a recording and reopen it later, or capture without opening a window.

This profiles process activity around a build. It does not currently provide CPU sampling, call stacks, dependency inference, or critical-path analysis.

## Build and install

You need Linux, Rust **1.95+**, and `strace`. On Debian/Ubuntu, install the native build dependencies:

```sh
sudo apt install build-essential pkg-config libx11-dev libxkbcommon-dev \
  libwayland-dev libgl1-mesa-dev strace
```

Then build from source:

```sh
git clone https://github.com/anuradhawick/fork-all.git
cd fork-all
cargo install --path ui --locked
fall install-desktop
```

Make sure Cargo's bin directory (usually `~/.cargo/bin`) is on your `PATH`. The Cargo package is named `fork-all`; it installs the `fall` binary. These commands install from the checkout, without requiring a crates.io release.

`fall install-desktop` registers a per-user launcher and dock icon using the executable's absolute path. Run it again if you move or reinstall the binary. No root access is needed for desktop registration.

## Profile a build

```sh
# Open the GUI and immediately record a command.
fall record -- cargo build --release

# Capture without a window, then inspect the recording later.
fall capture -o build.fall -- cargo build --release
fall open build.fall

# Opt in to filesystem events and whole-workload memory accounting.
fall capture --files --memory -o detailed.fall -- cargo build --release
```

The **File events** and **Memory** checkboxes sit before **Record** and are off by default.
Process capture uses strace's `--seccomp-bpf` filter; filesystem calls are excluded unless
requested. File events add tracing overhead.

Memory capture requires cgroup v2 with memory delegation and a running systemd user manager.
Fork All creates a temporary user unit automatically; no root access or manual cgroup setup
is required on systems that support this delegation. Unavailable memory capture reports an
error before running the command. The graph below the ruler shares the timeline's pan and
zoom, samples every 10 ms, and displays the kernel-recorded peak. This is memory charged to
the workload and its descendants, including cache and kernel allocations; it is not summed
RSS. Fork All, strace, and the temporary unit's keeper remain outside the measured cgroup.

New recordings use format version 2 and retain optional file events and memory samples.
Version 1 recordings still open; resaving them writes version 2.

Commands inherit the directory you launch `fall` from. In the GUI, you can set the command and working directory before recording. Starting without arguments opens an empty timeline. Use **Load example** to populate a synthetic timeline and sample execution settings.

The command field splits shell-style arguments; it does not execute a shell. For pipelines, redirection, or expansion, launch one explicitly:

```sh
fall record -- sh -c 'make clean && make -j8'
```

In the GUI, add commands under **Run before** to execute them in order in the selected directory before recording. A nonzero exit or launch failure skips the profiled command. These commands use the same argument parsing as the Command field. Saved recordings retain the run-before commands used for that capture and restore them when opened.

| Control | Action |
| --- | --- |
| Click a process row | Inspect its metadata and file operations |
| Drag horizontally | Pan the timeline |
| Shift + scroll | Pan the timeline horizontally |
| Ctrl + scroll | Zoom around the cursor |
| Fit | Show the whole recording |
| Follow live | Keep the view fitted while recording |
| Save / Open | Choose a `.fall` recording with a file picker |
| Output / diagnostics | Read command output and collector warnings |

File pickers use the desktop's XDG portal service. If unavailable, install `xdg-desktop-portal` and the backend for your desktop, such as `xdg-desktop-portal-gnome` or `xdg-desktop-portal-gtk`.

## Work on the project

The Cargo workspace separates the capture engine from the interface:

```text
core/   fork-all-core: capture backends, command preparation, parser, recordings
ui/     fork-all: egui interface, desktop integration, fall CLI
web/    static GitHub Pages landing page; no build step
```

The data flows from `StraceBackend` through `Parser` into normalized `Event`s. `Recording` reconstructs tasks and execution history; the UI consumes the same model as headless capture. Process IDs are scoped to a recording so PID reuse does not merge unrelated tasks, and executable changes are stored separately from process lifetimes.

Inside `ui/src/`, `cli.rs` defines the commands with clap derives. `app.rs` lays out panels and integrates with eframe. The `model/` module owns the recording, capture lifecycle, execution controls (including draft inputs), selection, and view state. Views edit form fields directly and call model methods for operations; there is no application action dispatcher. `model/timeline.rs` owns navigation and filtering, while `components/timeline.rs` paints the timeline. `components/toolbar.rs` renders controls and opens file pickers; the model loads and saves the chosen paths. `components/inspector.rs` renders the selected process, `desktop.rs` handles launcher registration, and `main.rs` starts the CLI. The core's `preparation` module executes the ordered run-before commands and handles cancellation.

`core/src/memory.rs` manages the temporary delegated cgroup and workload launcher.
`components/memory.rs` draws the optional memory series beneath the ruler.

```sh
cargo run                         # Launch the development GUI
cargo run -- record -- make -j8   # Start a capture from the checkout
cargo run -- install-desktop      # Register the development binary
cargo run -- --help               # Commands and options
cargo test --workspace            # Parser/model and CLI capture tests
cargo test -p fork-all-core       # Engine tests only
cargo fmt --all                   # Format the workspace
cargo fmt --all -- --check        # Check formatting
```

`ui` is the default workspace member, so `cargo run` works from the repository root. Use `--workspace` to run all tests. The CLI capture test uses a fixture collector; it does not establish real ptrace support on your machine.

### Formatting

Run `cargo fmt --all` to format the workspace with stable `rustfmt`. The shared `rustfmt.toml` uses four-space indentation, Unix line endings, and 100-column lines.

Existing blank lines between functions are preserved; stable rustfmt does not enforce inserting them. There are no custom formatting scripts or nightly requirements.

If the dock icon is missing only when launching from Snap-installed VS Code's integrated terminal, try a normal terminal or the Fork All launcher. The child process can inherit VS Code's Snap identity and confuse GNOME's app matching.

## Measurement limits

- **Capture overhead:** `strace` is a compatibility backend, not a low-overhead collector. There are no published overhead measurements yet.
- **Timing:** values are stored in integer nanoseconds, but the backend uses wall-clock timestamps with microsecond precision, not a monotonic clock.
- **Files and paths:** filesystem events are best-effort syscall observations, not complete byte-level I/O accounting. Arguments and paths are trace strings; working-directory inheritance and path resolution can be approximate or unknown.
- **Completeness:** task creation and exit tracking are best-effort. Diagnostics report parsing problems and unfinished records, but there is no reliable kernel event-loss accounting.
- **Storage:** versioned JSON recordings stay in memory; saving and loading are synchronous. Large traces are not yet benchmarked.
- **Output and stopping:** output is aggregated, bounded in the GUI, and not attributed per process. Stop kills the original process group; descendants that escape it may survive.
- **Permissions:** live tracing requires permission to use ptrace. A failed command or collector can still produce a partial recording; inspect its diagnostics.

Recordings include command arguments and filesystem paths. Review them before sharing. Command output is shown during capture but is not persisted in the recording format.

## Next up

The main priorities are an Aya eBPF backend with monotonic timing and event-loss reporting, controlled overhead benchmarks, and indexed asynchronous storage. Timeline navigation and analysis will grow on top of those foundations.

## Website

The single-page site lives in [`web/`](web/). Preview it with `python3 -m http.server 3000 --directory web`.

To publish it, select **GitHub Actions** under the repository's **Settings → Pages → Build and deployment → Source**. The included [Pages workflow](.github/workflows/pages.yml) deploys `web/` when its files change on `main`, or when you run the workflow manually.

## License

[GNU General Public License v3.0 only](LICENSE) (`GPL-3.0-only`).

The bundled [Material Icons font](ui/assets/fonts/) is licensed under Apache-2.0.
