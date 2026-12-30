use std::collections::HashMap;

use chrono::Duration;
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::config::ACTIVITY_GAS_URL;
use crate::core::date::{parse_ymd, today_wib};
use crate::core::http::{friendly_error, http_client, status_error};

pub const MAX_BACKDATE_DAYS: i64 = 30;
pub const KATEGORI: [&str; 6] = [
    "Manajemen",
    "Sales/CS",
    "Marketing/Kreatif",
    "Operasional",
    "Keuangan/Admin",
    "R&D",
];
pub const TIPE: [&str; 4] = [
    "Utama (Core)",
    "Rutin (Support)",
    "Ad-hoc (Mendadak)",
    "Luar Divisi (Cross)",
];
pub const BEBAN: [&str; 3] = ["Ringan", "Sedang", "Tinggi"];

// ---------------------------------------------------------------------------
// Logika murni (diuji unit test)
// ---------------------------------------------------------------------------

pub fn kategori_desc(kategori: &str) -> &'static str {
    match kategori {
        "Manajemen" => "Perencanaan strategis, koordinasi antar divisi, pengawasan operasional, penyusunan kebijakan sistem, evaluasi kinerja.",
        "Sales/CS" => "Komunikasi dengan klien, layanan pelanggan (CSO), demo produk, tindak lanjut klien, penawaran harga, hubungan kemitraan.",
        "Marketing/Kreatif" => "Desain promosi, pengelolaan media sosial, penulisan konten, kampanye digital, event pemasaran.",
        "Operasional" => "Penerimaan & penyusunan barang, packing pengiriman, kontrol stok gudang, logistik kurir, koordinasi operasional.",
        "Keuangan/Admin" => "Pembukuan transaksi, pembuatan invoice, penagihan, kas kecil, rekonsiliasi bank, administrasi kantor.",
        "R&D" => "Pengembangan formulasi/sistem baru, penelitian produk, pengujian mutu, perbaikan bug, dokumentasi riset.",
        _ => "",
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ActivityForm {
    pub tanggal: String,
    pub kategori: String,
    pub tipe: String,
    pub beban: String,
    pub deskripsi: String,
    pub mulai: String,
    pub selesai: String,
    pub output: String,
}

/// Parse jam `HH:MM` (jam 0-23, menit 0-59) menjadi menit sejak 00:00.
pub fn parse_hhmm(raw: &str) -> Option<i64> {
    let (h, m) = raw.trim().split_once(':')?;
    let hours: i64 = h.trim().parse().ok()?;
    let minutes: i64 = m.trim().parse().ok()?;
    if !(0..=23).contains(&hours) || !(0..=59).contains(&minutes) {
        return None;
    }
    Some(hours * 60 + minutes)
}

/// Format menit menjadi durasi ringkas, mis. `2j 30m` / `45m` / `3j`.
pub fn format_duration(minutes: i64) -> String {
    if minutes <= 0 {
        return "0m".to_string();
    }
    let h = minutes / 60;
    let m = minutes % 60;
    match (h, m) {
        (0, m) => format!("{m}m"),
        (h, 0) => format!("{h}j"),
        (h, m) => format!("{h}j {m}m"),
    }
}

/// Format rentang jam seperti balasan GAS web: `HH:MM - HH:MM`.
pub fn format_durasi_range(mulai: &str, selesai: &str) -> String {
    format!("{} - {}", mulai.trim(), selesai.trim())
}

/// Rentang waktu kerja; `Err` berisi pesan validasi untuk operator.
pub fn validate_time_range(mulai: &str, selesai: &str) -> Result<i64, String> {
    if mulai.trim().is_empty() || selesai.trim().is_empty() {
        return Err("Waktu mulai dan selesai wajib diisi.".to_string());
    }
    let start = parse_hhmm(mulai).ok_or_else(|| "Format waktu mulai tidak valid (HH:MM).".to_string())?;
    let end = parse_hhmm(selesai).ok_or_else(|| "Format waktu selesai tidak valid (HH:MM).".to_string())?;
    if end <= start {
        return Err("Waktu selesai harus lebih lambat dari waktu mulai.".to_string());
    }
    Ok(end - start)
}

/// Tanggal aktivitas: wajib, tidak di masa depan (WIB), maksimal 30 hari ke belakang.
pub fn validate_activity_date(tanggal: &str, today_ymd: &str) -> Result<(), String> {
    let raw = tanggal.trim();
    if raw.is_empty() {
        return Err("Tanggal aktivitas wajib dipilih.".to_string());
    }
    let date = parse_ymd(raw).ok_or_else(|| "Tanggal aktivitas tidak valid.".to_string())?;
    let today = parse_ymd(today_ymd).ok_or_else(|| "Tanggal acuan tidak valid.".to_string())?;
    if date > today {
        return Err("Tanggal aktivitas tidak boleh di masa depan (WIB).".to_string());
    }
    if date < today - Duration::days(MAX_BACKDATE_DAYS) {
        return Err(format!(
            "Input hanya boleh hingga {MAX_BACKDATE_DAYS} hari ke belakang."
        ));
    }
    Ok(())
}

/// Validasi form input (tanggal + field wajib + rentang waktu). Mengembalikan durasi menit.
pub fn validate_activity_form(form: &ActivityForm, today_ymd: &str) -> Result<i64, String> {
    validate_activity_date(&form.tanggal, today_ymd)?;
    if form.kategori.trim().is_empty() {
        return Err("Bidang atau divisi wajib dipilih.".to_string());
    }
    if form.deskripsi.trim().is_empty() {
        return Err("Deskripsi aktivitas wajib diisi.".to_string());
    }
    validate_time_range(&form.mulai, &form.selesai)
}

/// Body `submitActivity` sesuai kontrak web (`data.name` dari sesi).
pub fn submit_payload(username: &str, form: &ActivityForm) -> Value {
    json!({
        "action": "submitActivity",
        "data": {
            "name": username.trim(),
            "tanggal": form.tanggal.trim(),
            "kategori": form.kategori.trim(),
            "tipe": form.tipe.trim(),
            "beban": form.beban.trim(),
            "deskripsi": form.deskripsi.trim(),
            "mulai": form.mulai.trim(),
            "selesai": form.selesai.trim(),
            "output": form.output.trim(),
        }
    })
}

/// Body `editActivity` sesuai kontrak web.
pub fn edit_payload(username: &str, row_index: i64, form: &ActivityForm) -> Value {
    json!({
        "action": "editActivity",
        "rowIndex": row_index,
        "username": username.trim(),
        "data": {
            "kategori": form.kategori.trim(),
            "tipe": form.tipe.trim(),
            "beban": form.beban.trim(),
            "deskripsi": form.deskripsi.trim(),
            "mulai": form.mulai.trim(),
            "selesai": form.selesai.trim(),
            "output": form.output.trim(),
        }
    })
}

pub fn delete_payload(username: &str, row_index: i64) -> Value {
    json!({
        "action": "deleteActivity",
        "rowIndex": row_index,
        "username": username.trim(),
    })
}

pub fn login_payload(username: &str, password: &str) -> Value {
    json!({
        "action": "checkLogin",
        "username": username.trim(),
        "password": password,
    })
}

pub fn history_payload(username: &str, start_date: &str, end_date: &str) -> Value {
    json!({
        "action": "getUserActivities",
        "username": username.trim(),
        "startDate": start_date.trim(),
        "endDate": end_date.trim(),
    })
}

/// Balasan GAS: `success: false` menjadi error dengan pesan `msg`; lainnya diteruskan.
pub fn gas_response(value: Value, context: &str) -> Result<Value, String> {
    if value.get("success").and_then(|v| v.as_bool()) == Some(false) {
        let msg = value
            .get("msg")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|m| !m.is_empty())
            .unwrap_or(context);
        return Err(msg.to_string());
    }
    Ok(value)
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct User {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub role: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SessionUser {
    pub name: String,
    pub role: String,
}

pub fn parse_users(value: &Value) -> Vec<User> {
    value
        .get("data")
        .and_then(|d| d.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|item| {
                    let name = item.get("name").and_then(|v| v.as_str())?.trim();
                    if name.is_empty() {
                        return None;
                    }
                    let role = item.get("role").and_then(|v| v.as_str()).unwrap_or("").trim();
                    Some(User {
                        name: name.to_string(),
                        role: role.to_string(),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityRow {
    #[serde(default)]
    pub row_index: Option<i64>,
    #[serde(default)]
    pub tanggal: String,
    #[serde(default)]
    pub kategori: String,
    #[serde(default)]
    pub tipe: String,
    #[serde(default)]
    pub beban: String,
    #[serde(default)]
    pub aktivitas: String,
    #[serde(default)]
    pub mulai: String,
    #[serde(default)]
    pub selesai: String,
    #[serde(default)]
    pub durasi: String,
    #[serde(default)]
    pub output: String,
    #[serde(default)]
    pub nama: String,
}

fn text_of(item: &Value, key: &str) -> String {
    item.get(key)
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string()
}

fn index_of(item: &Value) -> Option<i64> {
    match item.get("rowIndex") {
        Some(Value::Number(n)) => n.as_i64(),
        Some(Value::String(s)) => s.trim().parse::<i64>().ok(),
        _ => None,
    }
}

/// Durasi menit dari data riwayat: utamakan `durasi` (`HH:MM - HH:MM`), fallback `mulai`/`selesai`.
pub fn row_duration_minutes(row: &ActivityRow) -> i64 {
    if let Some((a, b)) = row.durasi.split_once(" - ") {
        if let (Some(start), Some(end)) = (parse_hhmm(a), parse_hhmm(b)) {
            if end > start {
                return end - start;
            }
        }
    }
    if let (Some(start), Some(end)) = (parse_hhmm(&row.mulai), parse_hhmm(&row.selesai)) {
        if end > start {
            return end - start;
        }
    }
    0
}

pub fn normalize_history_row(item: &Value) -> Option<ActivityRow> {
    if !item.is_object() {
        return None;
    }
    let aktivitas = {
        let a = text_of(item, "aktivitas");
        if a.is_empty() {
            text_of(item, "deskripsi")
        } else {
            a
        }
    };
    let mut row = ActivityRow {
        row_index: index_of(item),
        tanggal: text_of(item, "tanggal"),
        kategori: text_of(item, "kategori"),
        tipe: text_of(item, "tipe"),
        beban: text_of(item, "beban"),
        aktivitas,
        mulai: text_of(item, "mulai"),
        selesai: text_of(item, "selesai"),
        durasi: text_of(item, "durasi"),
        output: text_of(item, "output"),
        nama: text_of(item, "nama"),
    };
    if row.durasi.is_empty() && parse_hhmm(&row.mulai).is_some() && parse_hhmm(&row.selesai).is_some() {
        row.durasi = format_durasi_range(&row.mulai, &row.selesai);
    }
    let all_empty = row.tanggal.is_empty()
        && row.aktivitas.is_empty()
        && row.kategori.is_empty()
        && row.output.is_empty()
        && row.durasi.is_empty();
    if all_empty {
        return None;
    }
    Some(row)
}

pub fn parse_history(value: &Value) -> Vec<ActivityRow> {
    let data = value.get("data");
    let arr = data
        .and_then(|d| d.as_array())
        .or_else(|| data.and_then(|d| d.get("activities")).and_then(|a| a.as_array()));
    match arr {
        Some(items) => items.iter().filter_map(normalize_history_row).collect(),
        None => Vec::new(),
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ActivitySummary {
    pub count: usize,
    pub total_minutes: i64,
    pub top_kategori: String,
}

pub fn summarize(rows: &[ActivityRow]) -> ActivitySummary {
    let mut total = 0i64;
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for row in rows {
        total += row_duration_minutes(row);
        if !row.kategori.is_empty() {
            *counts.entry(row.kategori.as_str()).or_insert(0) += 1;
        }
    }
    let mut top = String::new();
    let mut top_count = 0usize;
    let mut keys: Vec<&&str> = counts.keys().collect();
    keys.sort();
    for key in keys {
        let count = counts.get(*key).copied().unwrap_or(0);
        if count > top_count {
            top_count = count;
            top = (*key).to_string();
        }
    }
    ActivitySummary {
        count: rows.len(),
        total_minutes: total,
        top_kategori: top,
    }
}

// ---------------------------------------------------------------------------
// Klien GAS
// ---------------------------------------------------------------------------

pub struct ActivityApi {
    client: reqwest::Client,
    url: String,
}

impl ActivityApi {
    pub fn new() -> Result<Self, String> {
        Ok(Self {
            client: http_client()?,
            url: ACTIVITY_GAS_URL.to_string(),
        })
    }

    async fn post(&self, body: Value, context: &str) -> Result<Value, String> {
        let payload = serde_json::to_string(&body)
            .map_err(|e| format!("{context} - gagal menyusun permintaan: {e}"))?;
        let resp = self
            .client
            .post(&self.url)
            .header("Content-Type", "text/plain;charset=utf-8")
            .body(payload)
            .send()
            .await
            .map_err(|e| friendly_error(context, &e))?;
        let status = resp.status().as_u16();
        let text = resp
            .text()
            .await
            .map_err(|e| friendly_error(context, &e))?;
        if !(200..300).contains(&status) {
            return Err(status_error(context, status));
        }
        let value: Value = serde_json::from_str(&text)
            .map_err(|_| format!("{context} - respons server tidak dapat dibaca."))?;
        gas_response(value, context)
    }

    pub async fn fetch_users(&self) -> Result<Vec<User>, String> {
        let value = self
            .post(json!({ "action": "getUsersList" }), "Gagal memuat daftar karyawan")
            .await?;
        Ok(parse_users(&value))
    }

    pub async fn check_login(&self, username: &str, password: &str) -> Result<SessionUser, String> {
        let value = self
            .post(login_payload(username, password), "Login gagal")
            .await?;
        if value.get("success").and_then(|v| v.as_bool()) != Some(true) {
            return Err("Login gagal: respons server tidak dikenali.".to_string());
        }
        let name = value
            .get("name")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| username.trim());
        let role = value.get("role").and_then(|v| v.as_str()).unwrap_or("").trim();
        Ok(SessionUser {
            name: name.to_string(),
            role: role.to_string(),
        })
    }

    pub async fn submit_activity(&self, username: &str, form: &ActivityForm) -> Result<String, String> {
        let value = self
            .post(submit_payload(username, form), "Gagal menyimpan aktivitas")
            .await?;
        Ok(success_msg(&value, "Aktivitas berhasil direkam."))
    }

    pub async fn fetch_history(
        &self,
        username: &str,
        start_date: &str,
        end_date: &str,
    ) -> Result<Vec<ActivityRow>, String> {
        let value = self
            .post(
                history_payload(username, start_date, end_date),
                "Gagal memuat riwayat aktivitas",
            )
            .await?;
        Ok(parse_history(&value))
    }

    pub async fn edit_activity(
        &self,
        username: &str,
        row_index: i64,
        form: &ActivityForm,
    ) -> Result<String, String> {
        let value = self
            .post(edit_payload(username, row_index, form), "Gagal memperbarui aktivitas")
            .await?;
        Ok(success_msg(&value, "Perubahan aktivitas berhasil disimpan."))
    }

    pub async fn delete_activity(&self, username: &str, row_index: i64) -> Result<String, String> {
        let value = self
            .post(delete_payload(username, row_index), "Gagal menghapus aktivitas")
            .await?;
        Ok(success_msg(&value, "Aktivitas berhasil dihapus."))
    }
}

fn success_msg(value: &Value, fallback: &str) -> String {
    value
        .get("msg")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|m| !m.is_empty())
        .unwrap_or(fallback)
        .to_string()
}

// ---------------------------------------------------------------------------
// UI
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
enum LoadState {
    Loading,
    Ready,
    Failed(String),
}

#[derive(Clone, Copy)]
struct ActivitySignals {
    session: Signal<Option<SessionUser>>,
    users: Signal<Vec<User>>,
    login_user: Signal<String>,
    login_pass: Signal<String>,
    login_busy: Signal<bool>,
    login_error: Signal<Option<String>>,
    tanggal: Signal<String>,
    kategori: Signal<String>,
    tipe: Signal<String>,
    beban: Signal<String>,
    deskripsi: Signal<String>,
    mulai: Signal<String>,
    selesai: Signal<String>,
    output: Signal<String>,
    submitting: Signal<bool>,
    notice: Signal<Option<(bool, String)>>,
    form_error: Signal<Option<String>>,
    hist_start: Signal<String>,
    hist_end: Signal<String>,
    hist_rows: Signal<Vec<ActivityRow>>,
    hist_state: Signal<LoadState>,
    edit_row: Signal<Option<i64>>,
    edit_kategori: Signal<String>,
    edit_tipe: Signal<String>,
    edit_beban: Signal<String>,
    edit_deskripsi: Signal<String>,
    edit_mulai: Signal<String>,
    edit_selesai: Signal<String>,
    edit_output: Signal<String>,
    edit_busy: Signal<bool>,
    edit_error: Signal<Option<String>>,
    delete_row: Signal<Option<i64>>,
    deleting: Signal<bool>,
}

impl ActivitySignals {
    fn form(&self) -> ActivityForm {
        ActivityForm {
            tanggal: (self.tanggal)(),
            kategori: (self.kategori)(),
            tipe: (self.tipe)(),
            beban: (self.beban)(),
            deskripsi: (self.deskripsi)(),
            mulai: (self.mulai)(),
            selesai: (self.selesai)(),
            output: (self.output)(),
        }
    }

    fn edit_form(&self) -> ActivityForm {
        ActivityForm {
            tanggal: String::new(),
            kategori: (self.edit_kategori)(),
            tipe: (self.edit_tipe)(),
            beban: (self.edit_beban)(),
            deskripsi: (self.edit_deskripsi)(),
            mulai: (self.edit_mulai)(),
            selesai: (self.edit_selesai)(),
            output: (self.edit_output)(),
        }
    }
}

fn load_history(mut s: ActivitySignals, user: &SessionUser, start: &str, end: &str) {
    let username = user.name.clone();
    let start_date = start.trim().to_string();
    let end_date = if end.trim().is_empty() {
        start_date.clone()
    } else {
        end.trim().to_string()
    };
    s.hist_state.set(LoadState::Loading);
    spawn(async move {
        let result = match ActivityApi::new() {
            Ok(api) => api.fetch_history(&username, &start_date, &end_date).await,
            Err(err) => Err(err),
        };
        match result {
            Ok(rows) => {
                s.hist_rows.set(rows);
                s.hist_state.set(LoadState::Ready);
            }
            Err(err) => s.hist_state.set(LoadState::Failed(err)),
        }
    });
}

fn reload_current_history(s: ActivitySignals, user: &SessionUser) {
    let start = (s.hist_start)();
    let end = (s.hist_end)();
    load_history(s, user, &start, &end);
}

fn start_login(mut s: ActivitySignals) {
    if (s.login_busy)() {
        return;
    }
    let username = (s.login_user)().trim().to_string();
    let password = (s.login_pass)();
    if username.is_empty() {
        s.login_error
            .set(Some("Pilih atau isi nama pengguna terlebih dahulu.".to_string()));
        return;
    }
    s.login_error.set(None);
    s.login_busy.set(true);
    spawn(async move {
        let result = match ActivityApi::new() {
            Ok(api) => api.check_login(&username, &password).await,
            Err(err) => Err(err),
        };
        s.login_busy.set(false);
        drop(password);
        match result {
            Ok(user) => {
                let today = today_wib();
                s.login_pass.set(String::new());
                s.tanggal.set(today.clone());
                s.hist_start.set(today.clone());
                s.hist_end.set(today.clone());
                s.hist_rows.set(Vec::new());
                s.notice.set(None);
                s.form_error.set(None);
                s.session.set(Some(user.clone()));
                load_history(s, &user, &today, &today);
            }
            Err(err) => {
                s.login_pass.set(String::new());
                s.login_error.set(Some(err));
            }
        }
    });
}

fn logout(mut s: ActivitySignals) {
    s.session.set(None);
    s.login_user.set(String::new());
    s.login_pass.set(String::new());
    s.login_error.set(None);
    s.login_busy.set(false);
    s.hist_rows.set(Vec::new());
    s.hist_state.set(LoadState::Ready);
    s.notice.set(None);
    s.form_error.set(None);
    s.deskripsi.set(String::new());
    s.output.set(String::new());
    s.edit_row.set(None);
    s.delete_row.set(None);
    s.deleting.set(false);
}

fn submit_activity(mut s: ActivitySignals) {
    if (s.submitting)() {
        return;
    }
    let Some(user) = (s.session)() else {
        return;
    };
    let form = s.form();
    let today = today_wib();
    if let Err(err) = validate_activity_form(&form, &today) {
        s.form_error.set(Some(err));
        return;
    }
    s.form_error.set(None);
    s.notice.set(None);
    s.submitting.set(true);
    spawn(async move {
        let result = match ActivityApi::new() {
            Ok(api) => api.submit_activity(&user.name, &form).await,
            Err(err) => Err(err),
        };
        s.submitting.set(false);
        match result {
            Ok(msg) => {
                s.deskripsi.set(String::new());
                s.output.set(String::new());
                s.notice.set(Some((true, msg)));
                let start = (s.hist_start)();
                let end = (s.hist_end)();
                let tanggal = form.tanggal.trim();
                if tanggal >= start.as_str() && tanggal <= end.as_str() {
                    reload_current_history(s, &user);
                }
            }
            Err(err) => s.form_error.set(Some(err)),
        }
    });
}

fn open_edit(mut s: ActivitySignals, row: &ActivityRow) {
    let Some(index) = row.row_index else {
        s.notice.set(Some((
            false,
            "Baris ini tidak memiliki nomor baris (rowIndex); tidak dapat dikoreksi.".to_string(),
        )));
        return;
    };
    s.edit_row.set(Some(index));
    s.edit_kategori.set(row.kategori.clone());
    s.edit_tipe.set(row.tipe.clone());
    s.edit_beban.set(row.beban.clone());
    s.edit_deskripsi.set(row.aktivitas.clone());
    s.edit_mulai.set(row.mulai.clone());
    s.edit_selesai.set(row.selesai.clone());
    s.edit_output.set(row.output.clone());
    s.edit_error.set(None);
}

fn save_edit(mut s: ActivitySignals) {
    if (s.edit_busy)() {
        return;
    }
    let (Some(user), Some(index)) = ((s.session)(), (s.edit_row)()) else {
        return;
    };
    let form = s.edit_form();
    let today = today_wib();
    let mut dated = form.clone();
    dated.tanggal = today.clone();
    if let Err(err) = validate_activity_form(&dated, &today) {
        s.edit_error.set(Some(err));
        return;
    }
    s.edit_error.set(None);
    s.edit_busy.set(true);
    spawn(async move {
        let result = match ActivityApi::new() {
            Ok(api) => api.edit_activity(&user.name, index, &form).await,
            Err(err) => Err(err),
        };
        s.edit_busy.set(false);
        match result {
            Ok(msg) => {
                s.edit_row.set(None);
                s.notice.set(Some((true, msg)));
                reload_current_history(s, &user);
            }
            Err(err) => s.edit_error.set(Some(err)),
        }
    });
}

fn confirm_delete(mut s: ActivitySignals) {
    if (s.deleting)() {
        return;
    }
    let (Some(user), Some(index)) = ((s.session)(), (s.delete_row)()) else {
        return;
    };
    s.deleting.set(true);
    spawn(async move {
        let result = match ActivityApi::new() {
            Ok(api) => api.delete_activity(&user.name, index).await,
            Err(err) => Err(err),
        };
        s.deleting.set(false);
        match result {
            Ok(msg) => {
                s.delete_row.set(None);
                s.notice.set(Some((true, msg)));
                reload_current_history(s, &user);
            }
            Err(err) => {
                s.delete_row.set(None);
                s.notice.set(Some((false, err)));
            }
        }
    });
}

#[component]
pub fn Activity() -> Element {
    let mut s = ActivitySignals {
        session: use_signal(|| None::<SessionUser>),
        users: use_signal(Vec::<User>::new),
        login_user: use_signal(String::new),
        login_pass: use_signal(String::new),
        login_busy: use_signal(|| false),
        login_error: use_signal(|| None::<String>),
        tanggal: use_signal(|| today_wib()),
        kategori: use_signal(|| KATEGORI[0].to_string()),
        tipe: use_signal(|| TIPE[0].to_string()),
        beban: use_signal(|| BEBAN[0].to_string()),
        deskripsi: use_signal(String::new),
        mulai: use_signal(String::new),
        selesai: use_signal(String::new),
        output: use_signal(String::new),
        submitting: use_signal(|| false),
        notice: use_signal(|| None::<(bool, String)>),
        form_error: use_signal(|| None::<String>),
        hist_start: use_signal(|| today_wib()),
        hist_end: use_signal(|| today_wib()),
        hist_rows: use_signal(Vec::<ActivityRow>::new),
        hist_state: use_signal(|| LoadState::Ready),
        edit_row: use_signal(|| None::<i64>),
        edit_kategori: use_signal(|| KATEGORI[0].to_string()),
        edit_tipe: use_signal(|| TIPE[0].to_string()),
        edit_beban: use_signal(|| BEBAN[0].to_string()),
        edit_deskripsi: use_signal(String::new),
        edit_mulai: use_signal(String::new),
        edit_selesai: use_signal(String::new),
        edit_output: use_signal(String::new),
        edit_busy: use_signal(|| false),
        edit_error: use_signal(|| None::<String>),
        delete_row: use_signal(|| None::<i64>),
        deleting: use_signal(|| false),
    };

    // Muat daftar karyawan untuk saran username di layar login (gagal tidak memblokir login manual).
    use_effect(move || {
        spawn(async move {
            if let Ok(api) = ActivityApi::new() {
                if let Ok(list) = api.fetch_users().await {
                    if (s.users)().is_empty() && !list.is_empty() {
                        s.users.set(list);
                    }
                }
            }
        });
    });

    let session_now = (s.session)();
    let users_now = (s.users)();
    let login_busy_now = (s.login_busy)();
    let login_error_now = (s.login_error)();
    let notice_now = (s.notice)();
    let form_error_now = (s.form_error)();
    let submitting_now = (s.submitting)();
    let kategori_now = (s.kategori)();
    let tipe_now = (s.tipe)();
    let beban_now = (s.beban)();
    let edit_row_now = (s.edit_row)();
    let edit_error_now = (s.edit_error)();
    let edit_busy_now = (s.edit_busy)();
    let delete_row_now = (s.delete_row)();
    let deleting_now = (s.deleting)();
    let hist_state_now = (s.hist_state)();
    let hist_rows_now = (s.hist_rows)();
    let summary = summarize(&hist_rows_now);
    let summary_durasi = format_duration(summary.total_minutes);
    let summary_top = if summary.top_kategori.is_empty() {
        "-".to_string()
    } else {
        summary.top_kategori.clone()
    };
    let desc = kategori_desc(&kategori_now);
    let role_text = session_now
        .as_ref()
        .map(|u| {
            if u.role.is_empty() {
                "-".to_string()
            } else {
                u.role.clone()
            }
        })
        .unwrap_or_default();

    rsx! {
        div { class: "tool-doc tool-activity",
            if let Some(user) = session_now.clone() {
                div { class: "card doc-card activity-head",
                    div { class: "activity-user",
                        div {
                            div { class: "activity-name", "{user.name}" }
                            div { class: "m-note", "Role: {role_text} · Sesi hanya di memori (tidak tersimpan di disk)" }
                        }
                    }
                    div { class: "doc-actions",
                        button { class: "btn btn-secondary btn-sm", r#type: "button", onclick: move |_| reload_current_history(s, &user),
                            "Muat ulang riwayat" }
                        button { class: "btn btn-ghost btn-sm", r#type: "button", onclick: move |_| logout(s), "Keluar" }
                    }
                }

                if let Some((ok, text)) = notice_now {
                    div { class: if ok { "doc-notice ok" } else { "doc-notice err" }, role: if ok { "status" } else { "alert" },
                        span { "{text}" }
                        button { class: "btn btn-ghost btn-sm", r#type: "button", onclick: move |_| s.notice.set(None), "Tutup" }
                    }
                }

                div { class: "summary-grid",
                    div { class: "card summary-card kpi-accent", style: "border-left-color: var(--chart-1)",
                        div { class: "summary-label", "Aktivitas" }
                        div { class: "summary-value", "{summary.count}" }
                    }
                    div { class: "card summary-card kpi-accent", style: "border-left-color: var(--chart-6)",
                        div { class: "summary-label", "Total Durasi" }
                        div { class: "summary-value", "{summary_durasi}" }
                    }
                    div { class: "card summary-card kpi-accent", style: "border-left-color: var(--chart-5)",
                        div { class: "summary-label", "Kategori Terbanyak" }
                        div { class: "summary-value activity-summary-text", "{summary_top}" }
                    }
                }

                div { class: "doc-layout",
                    div { class: "doc-col",
                        div { class: "card doc-card",
                            h3 { class: "doc-card-title", "Input Aktivitas" }
                            div { class: "field-row",
                                label { class: "field", span { class: "field-label", "Tanggal (WIB) *" }
                                    input { class: "input", r#type: "date", value: "{s.tanggal}",
                                        oninput: move |evt| s.tanggal.set(evt.value()),
                                        onkeydown: move |evt| evt.stop_propagation() }
                                }
                                label { class: "field", span { class: "field-label", "Beban *" }
                                    select { class: "select", value: "{beban_now}",
                                        onchange: move |evt| s.beban.set(evt.value()),
                                        for b in BEBAN {
                                            option { key: "{b}", value: "{b}", "{b}" }
                                        }
                                    }
                                }
                            }
                            div { class: "field-row",
                                label { class: "field", span { class: "field-label", "Bidang / Divisi *" }
                                    select { class: "select", value: "{kategori_now}",
                                        onchange: move |evt| s.kategori.set(evt.value()),
                                        for k in KATEGORI {
                                            option { key: "{k}", value: "{k}", "{k}" }
                                        }
                                    }
                                }
                                label { class: "field", span { class: "field-label", "Tipe *" }
                                    select { class: "select", value: "{tipe_now}",
                                        onchange: move |evt| s.tipe.set(evt.value()),
                                        for t in TIPE {
                                            option { key: "{t}", value: "{t}", "{t}" }
                                        }
                                    }
                                }
                            }
                            if !desc.is_empty() {
                                p { class: "m-note", "{desc}" }
                            }
                            label { class: "field", span { class: "field-label", "Deskripsi Aktivitas *" }
                                textarea { class: "textarea", value: "{s.deskripsi}", placeholder: "Uraikan aktivitas yang dikerjakan",
                                    oninput: move |evt| s.deskripsi.set(evt.value()),
                                    onkeydown: move |evt| evt.stop_propagation() }
                            }
                            div { class: "field-row",
                                label { class: "field", span { class: "field-label", "Mulai (HH:MM) *" }
                                    input { class: "input", r#type: "time", value: "{s.mulai}",
                                        oninput: move |evt| s.mulai.set(evt.value()),
                                        onkeydown: move |evt| evt.stop_propagation() }
                                }
                                label { class: "field", span { class: "field-label", "Selesai (HH:MM) *" }
                                    input { class: "input", r#type: "time", value: "{s.selesai}",
                                        oninput: move |evt| s.selesai.set(evt.value()),
                                        onkeydown: move |evt| evt.stop_propagation() }
                                }
                            }
                            label { class: "field", span { class: "field-label", "Output" }
                                input { class: "input", r#type: "text", value: "{s.output}", placeholder: "Contoh: 1 SOP rilis, 3 desain ACC",
                                    oninput: move |evt| s.output.set(evt.value()),
                                    onkeydown: move |evt| evt.stop_propagation() }
                            }
                            if let Some(err) = form_error_now {
                                div { class: "doc-notice err", role: "alert", span { "{err}" } }
                            }
                            div { class: "doc-actions",
                                button { class: "btn btn-primary", r#type: "button", disabled: submitting_now, onclick: move |_| submit_activity(s),
                                    if submitting_now { "Mengirim..." } else { "Simpan Aktivitas" }
                                }
                                span { class: "m-note", "Tanggal maksimal 30 hari ke belakang; tidak bisa di masa depan." }
                            }
                        }
                    }

                    div { class: "doc-col",
                        div { class: "card doc-card",
                            h3 { class: "doc-card-title", "Riwayat Aktivitas" }
                            div { class: "activity-filter",
                                label { class: "field", span { class: "field-label", "Dari Tanggal" }
                                    input { class: "input", r#type: "date", value: "{s.hist_start}",
                                        oninput: move |evt| s.hist_start.set(evt.value()),
                                        onkeydown: move |evt| evt.stop_propagation() }
                                }
                                label { class: "field", span { class: "field-label", "Sampai Tanggal" }
                                    input { class: "input", r#type: "date", value: "{s.hist_end}",
                                        oninput: move |evt| s.hist_end.set(evt.value()),
                                        onkeydown: move |evt| evt.stop_propagation() }
                                }
                                button { class: "btn btn-secondary btn-sm", r#type: "button",
                                    onclick: move |_| {
                                        if let Some(user) = (s.session)() {
                                            reload_current_history(s, &user);
                                        }
                                    },
                                    "Tampilkan"
                                }
                            }
                            if delete_row_now.is_some() {
                                div { class: "doc-notice err", role: "alert",
                                    span { "Yakin ingin menghapus aktivitas ini secara permanen?" }
                                    button { class: "btn btn-secondary btn-sm", r#type: "button", disabled: deleting_now,
                                        onclick: move |_| s.delete_row.set(None), "Batal" }
                                    button { class: "btn btn-danger btn-sm", r#type: "button", disabled: deleting_now,
                                        onclick: move |_| confirm_delete(s), if deleting_now { "Menghapus..." } else { "Hapus" } }
                                }
                            }
                            match hist_state_now {
                                LoadState::Loading => rsx! {
                                    div { class: "state-panel", div { class: "spinner" } p { "Memuat riwayat aktivitas..." } }
                                },
                                LoadState::Failed(message) => rsx! {
                                    div { class: "state-panel error", role: "alert",
                                        p { class: "state-title", "Gagal memuat riwayat" }
                                        p { "{message}" }
                                        button { class: "btn btn-primary btn-sm", r#type: "button",
                                            onclick: move |_| {
                                                if let Some(user) = (s.session)() {
                                                    reload_current_history(s, &user);
                                                }
                                            },
                                            "Coba lagi"
                                        }
                                    }
                                },
                                LoadState::Ready => {
                                    if hist_rows_now.is_empty() {
                                        rsx! {
                                            div { class: "m-empty", "Belum ada aktivitas pada rentang tanggal ini." }
                                        }
                                    } else {
                                        rsx! {
                                            div { class: "activity-list",
                                                for (idx, row) in hist_rows_now.iter().enumerate() {
                                                    {
                                                        let row = row.clone();
                                                        let row_key = row.row_index.map(|i| i.to_string()).unwrap_or_else(|| format!("idx-{idx}"));
                                                        let durasi = if row.durasi.is_empty() {
                                                            format_duration(row_duration_minutes(&row))
                                                        } else {
                                                            row.durasi.clone()
                                                        };
                                                        let row_edit = row.clone();
                                                        let row_del = row.clone();
                                                        rsx! {
                                                            div { key: "{row_key}", class: "activity-item",
                                                                div { class: "activity-item-top",
                                                                    span { class: "activity-date", "{row.tanggal}" }
                                                                    span { class: "badge badge-info", "{row.kategori}" }
                                                                    span { class: "badge badge-neutral", "{row.tipe}" }
                                                                    span { class: "badge badge-warning", "{row.beban}" }
                                                                    span { class: "activity-durasi", "{durasi}" }
                                                                }
                                                                p { class: "activity-desc", "{row.aktivitas}" }
                                                                if !row.output.is_empty() {
                                                                    p { class: "m-note", "Output: {row.output}" }
                                                                }
                                                                div { class: "doc-actions",
                                                                    button { class: "btn btn-secondary btn-sm", r#type: "button", disabled: row.row_index.is_none(),
                                                                        onclick: move |_| open_edit(s, &row_edit), "Ubah" }
                                                                    button { class: "btn btn-ghost btn-sm danger-text", r#type: "button", disabled: row.row_index.is_none(),
                                                                        onclick: move |_| {
                                                                            s.delete_row.set(row_del.row_index);
                                                                            s.notice.set(None);
                                                                        }, "Hapus" }
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                if edit_row_now.is_some() {
                    div { class: "modal-backdrop",
                        div { class: "modal", role: "dialog", aria_modal: "true",
                            div { class: "modal-header",
                                h3 { class: "modal-title", "Koreksi Aktivitas" }
                                button { class: "btn btn-ghost btn-sm", r#type: "button", onclick: move |_| s.edit_row.set(None), "Tutup" }
                            }
                            div { class: "modal-body",
                                div { class: "field-row",
                                    label { class: "field", span { class: "field-label", "Bidang / Divisi *" }
                                        select { class: "select", value: "{s.edit_kategori}",
                                            onchange: move |evt| s.edit_kategori.set(evt.value()),
                                            for k in KATEGORI {
                                                option { key: "{k}", value: "{k}", "{k}" }
                                            }
                                        }
                                    }
                                    label { class: "field", span { class: "field-label", "Tipe *" }
                                        select { class: "select", value: "{s.edit_tipe}",
                                            onchange: move |evt| s.edit_tipe.set(evt.value()),
                                            for t in TIPE {
                                                option { key: "{t}", value: "{t}", "{t}" }
                                            }
                                        }
                                    }
                                }
                                label { class: "field", span { class: "field-label", "Beban *" }
                                    select { class: "select", value: "{s.edit_beban}",
                                        onchange: move |evt| s.edit_beban.set(evt.value()),
                                        for b in BEBAN {
                                            option { key: "{b}", value: "{b}", "{b}" }
                                        }
                                    }
                                }
                                label { class: "field", span { class: "field-label", "Deskripsi Aktivitas *" }
                                    textarea { class: "textarea", value: "{s.edit_deskripsi}",
                                        oninput: move |evt| s.edit_deskripsi.set(evt.value()),
                                        onkeydown: move |evt| evt.stop_propagation() }
                                }
                                div { class: "field-row",
                                    label { class: "field", span { class: "field-label", "Mulai *" }
                                        input { class: "input", r#type: "time", value: "{s.edit_mulai}",
                                            oninput: move |evt| s.edit_mulai.set(evt.value()),
                                            onkeydown: move |evt| evt.stop_propagation() }
                                    }
                                    label { class: "field", span { class: "field-label", "Selesai *" }
                                        input { class: "input", r#type: "time", value: "{s.edit_selesai}",
                                            oninput: move |evt| s.edit_selesai.set(evt.value()),
                                            onkeydown: move |evt| evt.stop_propagation() }
                                    }
                                }
                                label { class: "field", span { class: "field-label", "Output" }
                                    input { class: "input", r#type: "text", value: "{s.edit_output}",
                                        oninput: move |evt| s.edit_output.set(evt.value()),
                                        onkeydown: move |evt| evt.stop_propagation() }
                                }
                                if let Some(err) = edit_error_now {
                                    div { class: "doc-notice err", role: "alert", span { "{err}" } }
                                }
                            }
                            div { class: "modal-footer",
                                button { class: "btn btn-secondary", r#type: "button", disabled: edit_busy_now,
                                    onclick: move |_| s.edit_row.set(None), "Batal" }
                                button { class: "btn btn-primary", r#type: "button", disabled: edit_busy_now,
                                    onclick: move |_| save_edit(s), if edit_busy_now { "Menyimpan..." } else { "Simpan Perubahan" } }
                            }
                        }
                    }
                }
            } else {
                div { class: "card doc-card activity-login",
                    div {
                        h2 { class: "activity-title", "Masuk dengan akun tim" }
                        p { class: "m-note",
                            "Gunakan akun karyawan yang terdaftar. Sesi hanya tersimpan di memori."
                        }
                    }
                    label { class: "field", span { class: "field-label", "Nama Pengguna" }
                        input { class: "input", r#type: "text", value: "{s.login_user}", list: "activity-users",
                            placeholder: "Pilih atau ketik nama pengguna", autocomplete: "username",
                            oninput: move |evt| s.login_user.set(evt.value()),
                            onkeydown: move |evt| evt.stop_propagation() }
                        datalist { id: "activity-users",
                            for u in users_now.iter() {
                                option { key: "{u.name}", value: "{u.name}", "{u.name} ({u.role})" }
                            }
                        }
                    }
                    label { class: "field", span { class: "field-label", "Password" }
                        input { class: "input", r#type: "password", value: "{s.login_pass}",
                            placeholder: "Password", autocomplete: "current-password",
                            oninput: move |evt| s.login_pass.set(evt.value()),
                            onkeydown: move |evt| evt.stop_propagation() }
                    }
                    if let Some(err) = login_error_now {
                        div { class: "doc-notice err", role: "alert", span { "{err}" } }
                    }
                    div { class: "doc-actions",
                        button { class: "btn btn-primary", r#type: "button", disabled: login_busy_now, onclick: move |_| start_login(s),
                            if login_busy_now { "Memverifikasi..." } else { "Masuk" }
                        }
                        span { class: "m-note", "Password tidak disimpan di disk." }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn form() -> ActivityForm {
        ActivityForm {
            tanggal: "2026-12-30".to_string(),
            kategori: "Operasional".to_string(),
            tipe: "Utama (Core)".to_string(),
            beban: "Sedang".to_string(),
            deskripsi: "  Packing pesanan harian  ".to_string(),
            mulai: "09:00".to_string(),
            selesai: "11:30".to_string(),
            output: " 40 paket".to_string(),
        }
    }

    #[test]
    fn parses_and_validates_time_range() {
        assert_eq!(parse_hhmm("09:00"), Some(540));
        assert_eq!(parse_hhmm("23:59"), Some(1439));
        assert_eq!(parse_hhmm("24:00"), None);
        assert_eq!(parse_hhmm("9:60"), None);
        assert_eq!(parse_hhmm("bukan"), None);
        assert_eq!(parse_hhmm(""), None);
        assert_eq!(validate_time_range("09:00", "11:30"), Ok(150));
        assert!(validate_time_range("", "11:30").is_err());
        assert!(validate_time_range("11:30", "11:30").is_err());
        assert!(validate_time_range("12:00", "11:00").is_err());
        assert!(validate_time_range("25:00", "26:00").is_err());
    }

    #[test]
    fn formats_duration_readably() {
        assert_eq!(format_duration(0), "0m");
        assert_eq!(format_duration(-5), "0m");
        assert_eq!(format_duration(45), "45m");
        assert_eq!(format_duration(60), "1j");
        assert_eq!(format_duration(150), "2j 30m");
        assert_eq!(format_durasi_range("09:00", "11:30"), "09:00 - 11:30");
    }

    #[test]
    fn validates_activity_date_bounds() {
        let today = "2026-12-30";
        assert!(validate_activity_date("2026-12-30", today).is_ok());
        assert!(validate_activity_date("2026-11-30", today).is_ok());
        assert!(validate_activity_date("2026-11-29", today).is_err());
        assert!(validate_activity_date("2026-12-31", today).is_err());
        assert!(validate_activity_date("", today).is_err());
        assert!(validate_activity_date("30-12-2026", today).is_err());
    }

    #[test]
    fn validates_full_form() {
        let f = form();
        assert_eq!(validate_activity_form(&f, "2026-12-30"), Ok(150));
        let mut bad = f.clone();
        bad.deskripsi = "   ".to_string();
        assert!(validate_activity_form(&bad, "2026-12-30").is_err());
        let mut bad_time = f.clone();
        bad_time.selesai = "08:00".to_string();
        assert!(validate_activity_form(&bad_time, "2026-12-30").is_err());
        let mut bad_date = f.clone();
        bad_date.tanggal = "2027-01-01".to_string();
        assert!(validate_activity_form(&bad_date, "2026-12-30").is_err());
    }

    #[test]
    fn submit_payload_matches_web_contract() {
        let payload = submit_payload("  Firman  ", &form());
        assert_eq!(payload["action"], "submitActivity");
        let data = &payload["data"];
        assert_eq!(data["name"], "Firman");
        assert_eq!(data["tanggal"], "2026-12-30");
        assert_eq!(data["kategori"], "Operasional");
        assert_eq!(data["tipe"], "Utama (Core)");
        assert_eq!(data["beban"], "Sedang");
        assert_eq!(data["deskripsi"], "Packing pesanan harian");
        assert_eq!(data["mulai"], "09:00");
        assert_eq!(data["selesai"], "11:30");
        assert_eq!(data["output"], "40 paket");
        assert!(payload.get("username").is_none());
        assert_eq!(payload.as_object().map(|o| o.len()), Some(2));
    }

    #[test]
    fn edit_delete_login_history_payloads_match_web() {
        let edit = edit_payload("Firman", 12, &form());
        assert_eq!(edit["action"], "editActivity");
        assert_eq!(edit["rowIndex"], 12);
        assert_eq!(edit["username"], "Firman");
        assert_eq!(edit["data"]["deskripsi"], "Packing pesanan harian");
        assert!(edit["data"].get("name").is_none());
        assert!(edit["data"].get("tanggal").is_none());
        let del = delete_payload("Firman", 7);
        assert_eq!(del["action"], "deleteActivity");
        assert_eq!(del["rowIndex"], 7);
        let login = login_payload(" Firman ", " rahasia ");
        assert_eq!(login["action"], "checkLogin");
        assert_eq!(login["username"], "Firman");
        assert_eq!(login["password"], " rahasia ");
        let hist = history_payload("Firman", "2026-12-30", "2026-12-30");
        assert_eq!(hist["action"], "getUserActivities");
        assert_eq!(hist["startDate"], "2026-12-30");
        assert_eq!(hist["endDate"], "2026-12-30");
    }

    #[test]
    fn gas_response_maps_failure_and_passes_success() {
        let fail = json!({ "success": false, "msg": "Password salah" });
        assert_eq!(gas_response(fail, "Login gagal"), Err("Password salah".to_string()));
        let fail_no_msg = json!({ "success": false });
        assert_eq!(gas_response(fail_no_msg, "Login gagal"), Err("Login gagal".to_string()));
        let ok = json!({ "success": true, "name": "Firman" });
        assert_eq!(gas_response(ok.clone(), "Login gagal"), Ok(ok));
        let no_flag = json!({ "data": [] });
        assert_eq!(gas_response(no_flag.clone(), "Riwayat"), Ok(no_flag));
    }

    #[test]
    fn parses_users_and_history_from_gas_shapes() {
        let users = json!({
            "success": true,
            "data": [
                { "name": "Firman", "role": "SPV" },
                { "name": " ", "role": "Staff" },
                { "role": "Staff" }
            ]
        });
        let parsed = parse_users(&users);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].name, "Firman");
        assert_eq!(parsed[0].role, "SPV");

        let history = json!({
            "success": true,
            "data": [
                {
                    "rowIndex": 4,
                    "tanggal": "2026-12-30",
                    "kategori": "Operasional",
                    "tipe": "Utama (Core)",
                    "beban": "Sedang",
                    "aktivitas": "Packing",
                    "mulai": "09:00",
                    "selesai": "10:15",
                    "durasi": "09:00 - 10:15",
                    "output": "20 paket"
                },
                {
                    "rowIndex": "5",
                    "tanggal": "2026-12-30",
                    "kategori": "Sales/CS",
                    "deskripsi": "Balas chat pelanggan",
                    "mulai": "13:00",
                    "selesai": "14:00",
                    "output": "15 chat"
                },
                "baris rusak",
                {}
            ]
        });
        let rows = parse_history(&history);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].row_index, Some(4));
        assert_eq!(rows[0].aktivitas, "Packing");
        assert_eq!(rows[1].row_index, Some(5));
        assert_eq!(rows[1].aktivitas, "Balas chat pelanggan");
        assert_eq!(rows[1].durasi, "13:00 - 14:00");

        let nested = json!({ "data": { "activities": [ { "rowIndex": 1, "aktivitas": "A", "mulai": "08:00", "selesai": "09:00" } ] } });
        let rows2 = parse_history(&nested);
        assert_eq!(rows2.len(), 1);
        assert_eq!(rows2[0].durasi, "08:00 - 09:00");
        assert!(parse_history(&json!({ "data": null })).is_empty());
    }

    #[test]
    fn summaries_count_rows_minutes_and_top_category() {
        let rows = vec![
            ActivityRow {
                row_index: Some(1),
                kategori: "Operasional".to_string(),
                durasi: "09:00 - 10:30".to_string(),
                ..Default::default()
            },
            ActivityRow {
                row_index: Some(2),
                kategori: "Sales/CS".to_string(),
                mulai: "13:00".to_string(),
                selesai: "14:00".to_string(),
                ..Default::default()
            },
            ActivityRow {
                row_index: Some(3),
                kategori: "Operasional".to_string(),
                durasi: "25:00 - 26:00".to_string(),
                ..Default::default()
            },
        ];
        let sum = summarize(&rows);
        assert_eq!(sum.count, 3);
        assert_eq!(sum.total_minutes, 150);
        assert_eq!(sum.top_kategori, "Operasional");
        assert_eq!(format_duration(sum.total_minutes), "2j 30m");

        let empty = summarize(&[]);
        assert_eq!(empty.count, 0);
        assert_eq!(empty.total_minutes, 0);
        assert!(empty.top_kategori.is_empty());
    }

    #[test]
    fn session_user_holds_only_name_and_role() {
        let u = SessionUser {
            name: "Firman".to_string(),
            role: "SPV".to_string(),
        };
        let SessionUser { name, role } = u;
        assert_eq!(name, "Firman");
        assert_eq!(role, "SPV");
    }
}
