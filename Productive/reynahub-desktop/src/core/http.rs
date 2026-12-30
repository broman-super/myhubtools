use std::time::Duration;

pub const HTTP_TIMEOUT_SECS: u64 = 30;

/// Klien HTTP bersama dengan batas waktu agar UI tidak menggantung.
pub fn http_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(HTTP_TIMEOUT_SECS))
        .build()
        .map_err(|e| format!("Gagal menyiapkan klien HTTP: {e}"))
}

/// Ubah error jaringan menjadi pesan yang bisa dibaca operator.
pub fn friendly_error(context: &str, err: &reqwest::Error) -> String {
    if err.is_timeout() {
        return format!("{context} - koneksi habis waktu. Periksa jaringan lalu coba lagi.");
    }
    if err.is_connect() {
        return format!("{context} - tidak dapat terhubung ke server. Periksa jaringan lalu coba lagi.");
    }
    if err.is_request() || err.is_body() || err.is_decode() {
        return format!("{context} - koneksi bermasalah. Periksa jaringan lalu coba lagi.");
    }
    format!("{context}. Coba lagi sebentar lagi.")
}

/// Petakan status HTTP non-2xx ke pesan Indonesia (tanpa membocorkan token).
pub fn status_error(context: &str, status: u16) -> String {
    match status {
        401 | 403 => format!("{context} - akses ditolak (HTTP {status}). Periksa mode admin/PIN bila menulis data."),
        404 => format!("{context} - data atau endpoint tidak ditemukan (HTTP 404)."),
        409 => format!("{context} - data bentrok dengan data yang sudah ada (HTTP 409)."),
        429 => format!("{context} - terlalu banyak permintaan (HTTP 429). Tunggu sebentar lalu coba lagi."),
        s if s >= 500 => format!("{context} - server sedang bermasalah (HTTP {s}). Coba lagi sebentar lagi."),
        s => format!("{context} - permintaan ditolak (HTTP {s})."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_errors_are_friendly_and_mention_context() {
        assert!(status_error("Gagal memuat LATCH", 403).contains("akses ditolak"));
        assert!(status_error("Gagal memuat LATCH", 500).contains("server sedang bermasalah"));
        assert!(status_error("Gagal memuat LATCH", 418).contains("HTTP 418"));
    }
}
