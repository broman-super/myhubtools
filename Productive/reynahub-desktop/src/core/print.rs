use std::path::{Path, PathBuf};
use std::process::Command;

use crate::core::storage::app_data_dir;

/// Nama file aman untuk ekspor HTML (huruf, angka, `-`, `_`).
pub fn safe_file_stem(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches('_');
    if trimmed.is_empty() {
        "print".to_string()
    } else {
        trimmed.to_string()
    }
}

/// Tulis HTML ke `<appdata>/ReynaHub/print/<nama>.html` lalu kembalikan path-nya.
pub fn write_html_in(dir: &Path, name: &str, html: &str) -> Result<PathBuf, String> {
    let file = format!("{}.html", safe_file_stem(name));
    crate::core::storage::write_file_in(dir, &file, html)
}

pub fn print_dir() -> PathBuf {
    app_data_dir().join("print")
}

/// Ekspor HTML lalu buka di browser default (pengganti dialog cetak native).
pub fn print_html(name: &str, html: &str) -> Result<PathBuf, String> {
    let path = write_html_in(&print_dir(), name, html)?;
    open_path(&path)?;
    Ok(path)
}

/// Buka file lokal di aplikasi default.
pub fn open_path(path: &Path) -> Result<(), String> {
    let target = path.to_string_lossy().to_string();
    let mut cmd = build_open_command(&target, cfg!(target_os = "windows"), cfg!(target_os = "macos"));
    cmd.spawn()
        .map(|_| ())
        .map_err(|e| format!("Gagal membuka file di browser: {e}"))
}

/// Buka URL http/https di browser default. Skema lain ditolak.
pub fn open_url(url: &str) -> Result<(), String> {
    let trimmed = url.trim();
    if !(trimmed.starts_with("http://") || trimmed.starts_with("https://")) {
        return Err("URL harus diawali http:// atau https://".to_string());
    }
    let mut cmd = build_open_command(trimmed, cfg!(target_os = "windows"), cfg!(target_os = "macos"));
    cmd.spawn()
        .map(|_| ())
        .map_err(|e| format!("Gagal membuka link di browser: {e}"))
}

/// Perintah pembuka default per OS; dipisah agar bisa diuji tanpa menjalankan proses.
pub fn build_open_command(target: &str, windows: bool, macos: bool) -> Command {
    if windows {
        let mut cmd = Command::new("cmd");
        cmd.args(["/C", "start", "", target]);
        cmd
    } else if macos {
        let mut cmd = Command::new("open");
        cmd.arg(target);
        cmd
    } else {
        let mut cmd = Command::new("xdg-open");
        cmd.arg(target);
        cmd
    }
}

/// Escape teks untuk disisipkan ke HTML.
pub fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_file_stem_strips_unsafe_chars() {
        assert_eq!(safe_file_stem("Faktur 2026/01 #3"), "Faktur_2026_01__3");
        assert_eq!(safe_file_stem("///"), "print");
    }

    #[test]
    fn write_html_appends_extension_and_escapes() {
        let dir = std::env::temp_dir().join(format!("reynahub-print-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = write_html_in(&dir, "label", "<b>Halo</b>").expect("tulis");
        assert_eq!(path.file_name().and_then(|s| s.to_str()), Some("label.html"));
        assert_eq!(std::fs::read_to_string(&path).expect("baca"), "<b>Halo</b>");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn escape_html_handles_special_chars() {
        assert_eq!(escape_html("<a & \"b\">"), "&lt;a &amp; &quot;b&quot;&gt;");
    }

    #[test]
    fn open_url_rejects_non_http_scheme() {
        assert!(open_url("file:///C:/Windows/System32/calc.exe").is_err());
        assert!(open_url("javascript:alert(1)").is_err());
    }

    #[test]
    fn open_command_uses_start_on_windows() {
        let cmd = build_open_command("https://contoh.id", true, false);
        assert_eq!(cmd.get_program(), "cmd");
        let args: Vec<String> = cmd.get_args().map(|a| a.to_string_lossy().to_string()).collect();
        assert_eq!(args, vec!["/C", "start", "", "https://contoh.id"]);
        let mac = build_open_command("https://contoh.id", false, true);
        assert_eq!(mac.get_program(), "open");
    }
}
