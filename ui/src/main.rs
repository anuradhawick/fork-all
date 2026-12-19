mod app;
mod cli;
mod components;
mod desktop;
mod format;
mod icons;
mod model;

fn main() -> eframe::Result<()> {
    cli::run()
}
