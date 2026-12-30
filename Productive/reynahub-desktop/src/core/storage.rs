use std::path::{Path, PathBuf};

/// Folder data aplikasi: `%APPDATA%\ReynaHub` (fallback ke profil pengguna / temp).
pub fn app_data_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join("AppData").join("Roaming"))
        })
        .unwrap_or_else(std::env::temp_dir);
    base.join("ReynaHub")
}

pub fn meta_last_csv_path() -> PathBuf {
    app_data_dir().join("meta-last.csv")
}

pub fn write_file_in(dir: &Path, name: &str, content: &str) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("Gagal membuat folder data: {e}"))?;
    let path = dir.join(name);
    std::fs::write(&path, content).map_err(|e| format!("Gagal menulis file: {e}"))?;
    Ok(path)
}

pub fn read_file_in(dir: &Path, name: &str) -> Option<String> {
    std::fs::read_to_string(dir.join(name)).ok()
}

/// Simpan teks CSV Meta terakhir ke folder data aplikasi.
pub fn save_meta_csv(text: &str) -> Result<(), String> {
    let path = meta_last_csv_path();
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    write_file_in(dir, "meta-last.csv", text).map(|_| ())
}

pub fn load_meta_csv() -> Option<String> {
    std::fs::read_to_string(meta_last_csv_path()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_dir() -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!(
            "reynahub-storage-test-{}-{}",
            std::process::id(),
            n
        ));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn write_and_read_roundtrip() {
        let dir = temp_dir();
        let path = write_file_in(&dir, "contoh.csv", "a,b\n1,2").expect("tulis");
        assert!(path.exists());
        assert_eq!(read_file_in(&dir, "contoh.csv").as_deref(), Some("a,b\n1,2"));
        assert_eq!(read_file_in(&dir, "tidak-ada.csv"), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn app_data_dir_ends_with_reynahub() {
        assert!(app_data_dir().ends_with("ReynaHub"));
    }
}
