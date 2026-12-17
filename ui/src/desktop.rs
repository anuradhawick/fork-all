use std::{env, fs, io, path::Path};

pub const APP_ID: &str = "io.github.anuradhawick.ForkAll";
pub const ICON_PNG: &[u8] = include_bytes!("../assets/fork-all.png");

/// Register the installed executable with the current user's Linux desktop.
pub fn install() -> io::Result<()> {
    let data_home = env::var_os("XDG_DATA_HOME")
        .map(std::path::PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| env::var_os("HOME").map(|home| Path::new(&home).join(".local/share")))
        .ok_or_else(|| io::Error::other("neither XDG_DATA_HOME nor HOME is set"))?;
    let entry = install_at(&data_home, &env::current_exe()?)?;
    println!("Installed Fork All desktop entry: {}", entry.display());
    Ok(())
}

fn desktop_value(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
        .replace('\t', "\\t")
}

fn install_at(data_home: &Path, executable: &Path) -> io::Result<std::path::PathBuf> {
    let executable = executable
        .to_str()
        .ok_or_else(|| io::Error::other("executable path is not UTF-8"))?;
    // Exec uses its own quoting rules in addition to desktop-entry string escaping.
    let quoted = executable
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('`', "\\`")
        .replace('$', "\\$")
        .replace('%', "%%");
    let exec = desktop_value(&format!("\"{quoted}\""));
    let icons = data_home.join("icons/hicolor/256x256/apps");
    let applications = data_home.join("applications");
    fs::create_dir_all(&icons)?;
    fs::create_dir_all(&applications)?;
    let icon = icons.join(format!("{APP_ID}.png"));
    fs::write(&icon, ICON_PNG)?;
    let icon = icon
        .to_str()
        .ok_or_else(|| io::Error::other("icon path is not UTF-8"))?;
    let entry = applications.join(format!("{APP_ID}.desktop"));
    fs::write(
        &entry,
        format!(
            "[Desktop Entry]\nType=Application\nName=Fork All\nComment=Profile build processes and filesystem activity\nExec={exec}\nIcon={}\nTerminal=false\nCategories=Development;Profiling;\nStartupWMClass={APP_ID}\n",
            desktop_value(icon)
        ),
    )?;
    Ok(entry)
}
