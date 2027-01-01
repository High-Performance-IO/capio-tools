//! The entry of the application in the desktop of Linux, with its icon.
//!
//! Wayland has no request to set the icon of a window: the compositor looks up the desktop entry
//! that has the `app_id` of the window and reads its `Icon`. A window that runs from a build tree
//! therefore shows the generic icon unless the entry and the icon are in the data directories of
//! the user. This writes them there, once, and leaves them alone when they are already right. X11
//! still gets the icon from the window itself, but the entry also gives it the icon of its task.

use std::path::{Path, PathBuf};

const APP_ID: &str = "capio-tools";
const ICON: &[u8] = include_bytes!("../../assets/icons/app.svg");

/// The content of the desktop entry, with the program at `exec`.
fn entry(exec: &Path) -> String {
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=capio-tools\n\
         Comment=Describe a workflow for CAPIO, configure its servers, and watch them\n\
         Exec={}\n\
         Icon=capio-tools\n\
         StartupWMClass=capio-tools\n\
         StartupNotify=true\n\
         Terminal=false\n\
         Categories=Development;\n\
         Keywords=CAPIO;monitor;workflow;\n",
        quoted(exec)
    )
}

/// The program path as the `Exec` key wants it: quoted when it has characters that need it, with
/// `%` doubled so that it is not a field code.
fn quoted(exec: &Path) -> String {
    let text = exec.to_string_lossy().replace('%', "%%");
    if !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_-./+".contains(c))
    {
        return text;
    }
    let mut out = String::from("\"");
    for c in text.chars() {
        if matches!(c, '"' | '`' | '$' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('"');
    out
}

/// Where the data of the user is, as the XDG base directory specification says.
fn data_home() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("XDG_DATA_HOME") {
        let path = PathBuf::from(dir);
        if path.is_absolute() {
            return Some(path);
        }
    }
    std::env::var_os("HOME")
        .filter(|home| !home.is_empty())
        .map(|home| PathBuf::from(home).join(".local").join("share"))
}

/// Write `content` at `path` if it is not there or is different. True when it was written.
fn write_if_changed(path: &Path, content: &[u8]) -> bool {
    if std::fs::read(path).is_ok_and(|current| current == content) {
        return false;
    }
    if let Some(parent) = path.parent()
        && std::fs::create_dir_all(parent).is_err()
    {
        return false;
    }
    std::fs::write(path, content).is_ok()
}

/// Ask the desktop tools to notice a new entry or icon. These programs are optional; a missing
/// tool must not make the window fail to open.
fn refresh(command: &str, path: &Path) {
    let _ = std::process::Command::new(command)
        .arg(path)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
}

/// Put the desktop entry and the icon where the compositor of the user finds them. Failures leave
/// the window as it was without them, so they are ignored.
#[cfg(target_os = "linux")]
pub fn install() {
    let Ok(exec) = std::env::current_exe() else {
        return;
    };
    let exec = std::fs::canonicalize(&exec).unwrap_or(exec);
    let Some(home) = data_home() else {
        return;
    };
    let applications = home.join("applications");
    let entry_path = applications.join(format!("{APP_ID}.desktop"));
    let icons = home.join("icons").join("hicolor");
    let icon = icons
        .join("scalable")
        .join("apps")
        .join(format!("{APP_ID}.svg"));
    let entry_changed = write_if_changed(&entry_path, entry(&exec).as_bytes());
    let icon_changed = write_if_changed(&icon, ICON);

    // GNOME and other shells can keep their own desktop and icon databases. Refresh them only
    // when this launch changed something (or their cache is absent), not on every frame.
    if entry_changed || !applications.join("mimeinfo.cache").exists() {
        refresh("update-desktop-database", &applications);
    }
    if icon_changed || !icons.join("icon-theme.cache").exists() {
        let _ = std::process::Command::new("gtk-update-icon-cache")
            .arg("-f")
            .arg("-t")
            .arg(&icons)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
    }
}

#[cfg(not(target_os = "linux"))]
pub fn install() {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entry_names_the_program_and_its_icon() {
        let text = entry(Path::new("/usr/bin/capio-tools"));
        assert!(text.contains("\nExec=/usr/bin/capio-tools\n"));
        assert!(text.contains("\nIcon=capio-tools\n"));
        assert!(text.contains("\nStartupWMClass=capio-tools\n"));
    }

    #[test]
    fn exec_quotes_spaces_and_escapes_field_codes() {
        assert_eq!(
            quoted(Path::new("/home/marco/My Tools/capio-tools")),
            "\"/home/marco/My Tools/capio-tools\""
        );
        assert_eq!(
            quoted(Path::new("/home/marco/a%b/capio-tools")),
            "\"/home/marco/a%%b/capio-tools\""
        );
        assert_eq!(
            quoted(Path::new("/home/marco/a \"b\"/capio-tools")),
            "\"/home/marco/a \\\"b\\\"/capio-tools\""
        );
    }
}
