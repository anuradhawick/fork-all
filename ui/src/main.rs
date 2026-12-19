mod app;
mod cli;
mod desktop;
mod format;
mod icons;
mod inspector;
mod model;
mod timeline;
mod toolbar;

fn main() -> eframe::Result<()> {
    cli::run()
}
