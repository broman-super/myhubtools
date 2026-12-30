use std::collections::{BTreeMap, BTreeSet};

use chrono::{DateTime, Utc};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::config::{OUTBOUND_GAS_URL, SUPABASE_ANON_KEY, SUPABASE_URL};
use crate::core::date::{now_wib, wib_offset};
use crate::core::http::{friendly_error, http_client, status_error};
use crate::core::print::{escape_html, print_html};
use crate::core::storage::{app_data_dir, read_file_in, write_file_in};

pub const PENGENAL_FILE: &str = "outbound-pengenal.json";

// ---------------------------------------------------------------------------
// Logika murni (diuji unit test)
// ---------------------------------------------------------------------------

/// Setelan pengenal resi (dipotong dari depan/akhir sebelum disimpan).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pengenal {
    #[serde(default)]
    pub aktif: bool,
    #[serde(default)]
    pub kode: String,
    #[serde(default)]
    pub posisi: String,
}

impl Default for Pengenal {
    fn default() -> Self {
        Self {
            aktif: false,
            kode: String::new(),
            posisi: "depan".to_string(),
        }
    }
}

impl Pengenal {
    pub fn sanitized(self) -> Self {
        Self {
            aktif: self.aktif,
            kode: normalize_pengenal_code(&self.kode),
            posisi: if self.posisi == "akhir" {
                "akhir".to_string()
            } else {
                "depan".to_string()
            },
        }
    }
}

/// Hanya A-Z/0-9, huruf besar, maksimal 5 karakter.
pub fn normalize_pengenal_code(raw: &str) -> String {
    raw.to_ascii_uppercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(5)
        .collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppliedPengenal {
    pub resi: String,
    pub dipotong: bool,
}

/// Potong kode pengenal di depan/akhir. Tidak memotong bila tidak cocok/kosong/nonaktif.
pub fn apply_pengenal(resi_mentah: &str, cfg: &Pengenal) -> AppliedPengenal {
    let utuh = AppliedPengenal {
        resi: resi_mentah.to_string(),
        dipotong: false,
    };
    if !cfg.aktif {
        return utuh;
    }
    let kode = cfg.kode.to_ascii_uppercase();
    if kode.is_empty() || resi_mentah.len() <= kode.len() {
        return utuh;
    }
    if cfg.posisi == "akhir" {
        let start = resi_mentah.len() - kode.len();
        if !resi_mentah.is_char_boundary(start) {
            return utuh;
        }
        if resi_mentah[start..].eq_ignore_ascii_case(&kode) {
            let sisa = &resi_mentah[..start];
            if !sisa.is_empty() {
                return AppliedPengenal {
                    resi: sisa.to_string(),
                    dipotong: true,
                };
            }
        }
        return utuh;
    }
    if resi_mentah.is_char_boundary(kode.len())
        && resi_mentah[..kode.len()].eq_ignore_ascii_case(&kode)
    {
        let sisa = &resi_mentah[kode.len()..];
        if !sisa.is_empty() {
            return AppliedPengenal {
                resi: sisa.to_string(),
                dipotong: true,
            };
        }
    }
    utuh
}

pub fn pengenal_preview(code: &str, posisi: &str, aktif: bool) -> String {
    let kode = normalize_pengenal_code(code);
    if kode.is_empty() {
        return "Isi kode pengenal dulu untuk melihat contoh.".to_string();
    }
    let contoh = if posisi == "akhir" {
        format!("1234567890{kode}")
    } else {
        format!("{kode}1234567890")
    };
    let cfg = Pengenal {
        aktif: true,
        kode,
        posisi: posisi.to_string(),
    };
    let hasil = apply_pengenal(&contoh, &cfg);
    format!(
        "Contoh: {contoh} → {}{}",
        hasil.resi,
        if aktif {
            ""
        } else {
            " (pemotongan nonaktif — resi disimpan utuh)"
        }
    )
}

pub fn load_pengenal() -> Pengenal {
    let dir = app_data_dir();
    let Some(raw) = read_file_in(&dir, PENGENAL_FILE) else {
        return Pengenal::default();
    };
    match serde_json::from_str::<Pengenal>(&raw) {
        Ok(cfg) => cfg.sanitized(),
        Err(_) => Pengenal::default(),
    }
}

pub fn save_pengenal(cfg: &Pengenal) -> Result<(), String> {
    let clean = cfg.clone().sanitized();
    let text = serde_json::to_string(&clean)
        .map_err(|e| format!("Gagal menyusun setelan pengenal: {e}"))?;
    write_file_in(&app_data_dir(), PENGENAL_FILE, &text).map(|_| ())
}

pub fn detect_courier(resi: &str) -> &'static str {
    if resi.starts_with("SHPE") {
        "POS Indonesia"
    } else if resi.starts_with("SPX") {
        "Shopee Express"
    } else if resi.starts_with("CM")
        || (resi.len() == 15 && resi.chars().all(|c| c.is_ascii_digit()))
    {
        "JNE"
    } else if resi.starts_with("IDS") {
        "ID Express"
    } else if resi.starts_with("JP")
        || resi.starts_with("JX")
        || resi.starts_with("JT")
        || resi.starts_with("JY")
        || resi.starts_with("JD")
    {
        "J&T"
    } else if resi.starts_with("00") {
        "SiCepat"
    } else {
        "Lainnya"
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AddScan {
    Added(String),
    Duplicate,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OutboundSession {
    pub by_courier: Vec<(String, Vec<String>)>,
    pub duplicates: BTreeMap<String, usize>,
}

impl OutboundSession {
    pub fn has_resi(&self, resi: &str) -> bool {
        self.by_courier
            .iter()
            .any(|(_, list)| list.iter().any(|r| r == resi))
    }

    pub fn add_scan(&mut self, resi: &str) -> AddScan {
        if resi.trim().is_empty() {
            return AddScan::Duplicate;
        }
        if self.has_resi(resi) {
            *self.duplicates.entry(resi.to_string()).or_insert(0) += 1;
            return AddScan::Duplicate;
        }
        let courier = detect_courier(resi).to_string();
        if let Some((_, list)) = self
            .by_courier
            .iter_mut()
            .find(|(name, _)| *name == courier)
        {
            list.push(resi.to_string());
        } else {
            self.by_courier.push((courier.clone(), vec![resi.to_string()]));
        }
        AddScan::Added(courier)
    }

    /// Hapus resi dari sesi; pembersih penanda dobel dilakukan bila resi sudah tidak ada.
    pub fn remove_resi(&mut self, resi: &str) -> bool {
        let mut removed = false;
        for (_, list) in self.by_courier.iter_mut() {
            let before = list.len();
            list.retain(|r| r != resi);
            if list.len() != before {
                removed = true;
            }
        }
        self.by_courier.retain(|(_, list)| !list.is_empty());
        if removed && !self.has_resi(resi) {
            self.duplicates.remove(resi);
        }
        removed
    }

    /// Hapus satu entri untuk setiap resi yang ditandai dobel di sesi.
    pub fn remove_session_duplicates(&mut self) -> usize {
        let keys: Vec<String> = self.duplicates.keys().cloned().collect();
        let mut removed = 0usize;
        for key in keys {
            if self.has_resi(&key) {
                if self.remove_resi(&key) {
                    removed += 1;
                }
            } else {
                self.duplicates.remove(&key);
            }
        }
        removed
    }

    pub fn all_resi(&self) -> Vec<String> {
        let mut out = Vec::new();
        for (_, list) in &self.by_courier {
            for resi in list {
                if !out.iter().any(|r: &String| r == resi) {
                    out.push(resi.clone());
                }
            }
        }
        out
    }

    pub fn courier_entries(&self) -> Vec<(String, usize)> {
        self.by_courier
            .iter()
            .filter(|(_, list)| !list.is_empty())
            .map(|(name, list)| (name.clone(), list.len()))
            .collect()
    }

    pub fn total(&self) -> usize {
        self.by_courier.iter().map(|(_, list)| list.len()).sum()
    }

    pub fn has_duplicates(&self) -> bool {
        !self.duplicates.is_empty()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DbDuplicate {
    pub waktu: String,
    pub id: String,
    pub ekspedisi: String,
    pub jumlah: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OutboundRow {
    pub id: i64,
    pub id_penginputan: String,
    pub waktu: String,
    pub resi: String,
    pub ekspedisi: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
struct RawOutbound {
    id: Option<i64>,
    id_penginputan: Option<String>,
    waktu: Option<String>,
    resi: Option<String>,
    ekspedisi: Option<String>,
}

pub fn parse_outbound_rows(value: &Value) -> Result<Vec<OutboundRow>, String> {
    let arr = value
        .as_array()
        .ok_or_else(|| "Format data paket dari server tidak dikenali.".to_string())?;
    let rows: Vec<RawOutbound> = serde_json::from_value(Value::Array(arr.clone()))
        .map_err(|e| format!("Format data paket dari server tidak dikenali: {e}"))?;
    Ok(rows
        .into_iter()
        .map(|r| OutboundRow {
            id: r.id.unwrap_or(0),
            id_penginputan: r.id_penginputan.unwrap_or_default().trim().to_string(),
            waktu: r.waktu.unwrap_or_default().trim().to_string(),
            resi: r.resi.unwrap_or_default().trim().to_string(),
            ekspedisi: r.ekspedisi.unwrap_or_default().trim().to_string(),
        })
        .collect())
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RiwayatGroup {
    pub id: String,
    pub waktu: String,
    pub jumlah: usize,
    pub jumlah_ekspedisi: usize,
    pub ringkasan: String,
}

/// Grup riwayat per `id_penginputan` sesuai urutan baris (id desc = terbaru dulu).
pub fn group_riwayat(rows: &[OutboundRow]) -> Vec<RiwayatGroup> {
    let mut order: Vec<String> = Vec::new();
    let mut counts: BTreeMap<String, (usize, BTreeSet<String>)> = BTreeMap::new();
    let mut first_waktu: BTreeMap<String, String> = BTreeMap::new();
    for row in rows {
        let id = row.id_penginputan.trim();
        if id.is_empty() {
            continue;
        }
        if !counts.contains_key(id) {
            order.push(id.to_string());
            first_waktu.insert(
                id.to_string(),
                if row.waktu.trim().is_empty() {
                    "-".to_string()
                } else {
                    row.waktu.trim().to_string()
                },
            );
        }
        let entry = counts.entry(id.to_string()).or_insert_with(|| (0, BTreeSet::new()));
        entry.0 += 1;
        if !row.ekspedisi.trim().is_empty() {
            entry.1.insert(row.ekspedisi.trim().to_string());
        }
    }
    order
        .into_iter()
        .map(|id| {
            let (n, kurir) = counts.get(&id).cloned().unwrap_or((0, BTreeSet::new()));
            let waktu = first_waktu.get(&id).cloned().unwrap_or_else(|| "-".to_string());
            RiwayatGroup {
                id: id.clone(),
                waktu,
                jumlah: n,
                jumlah_ekspedisi: kurir.len(),
                ringkasan: format!("{} paket · {} ekspedisi", n, kurir.len()),
            }
        })
        .collect()
}

pub fn filter_riwayat_rows(rows: &[OutboundRow], query: &str) -> Vec<OutboundRow> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return rows.to_vec();
    }
    rows.iter()
        .filter(|r| {
            r.resi.to_lowercase().contains(&q)
                || r.ekspedisi.to_lowercase().contains(&q)
                || r.id_penginputan.to_lowercase().contains(&q)
        })
        .cloned()
        .collect()
}

/// Pisahkan `"dd-MM-yyyy, HH:mm"` atau varian spasi menjadi tanggal & jam.
pub fn pecah_waktu(waktu: &str) -> (String, String) {
    let w = if waktu.trim().is_empty() {
        "-"
    } else {
        waktu.trim()
    };
    let split_char = if w.contains(',') { ',' } else { ' ' };
    let mut parts = w.split(split_char);
    let tgl = parts.next().unwrap_or("-").trim();
    let jam = parts.next().unwrap_or("-").trim();
    (
        if tgl.is_empty() { "-".to_string() } else { tgl.to_string() },
        if jam.is_empty() { "-".to_string() } else { jam.to_string() },
    )
}

pub fn format_waktu_outbound(now: DateTime<Utc>) -> String {
    let w = now.with_timezone(&wib_offset());
    format!("{}, {}", w.format("%d-%m-%Y"), w.format("%H:%M"))
}

pub fn new_id_penginputan(millis: i64) -> String {
    format!("TRX-{millis}")
}

pub fn sanitize_in_value(resi: &str) -> String {
    resi.replace(['"', '\\'], "")
}

/// Filter PostgREST `resi=in.("a","b")`.
pub fn build_dup_filter(resi: &[String]) -> String {
    let joined = resi
        .iter()
        .map(|r| format!("\"{}\"", sanitize_in_value(r)))
        .collect::<Vec<_>>()
        .join(",");
    format!("in.({joined})")
}

pub fn chunk_resi(resi: &[String], size: usize) -> Vec<Vec<String>> {
    let mut unique: Vec<String> = Vec::new();
    for r in resi {
        if !unique.iter().any(|u| u == r) {
            unique.push(r.clone());
        }
    }
    if size == 0 {
        return vec![unique];
    }
    unique.chunks(size).map(|c| c.to_vec()).collect()
}

pub fn record_db_duplicates(rows: &[OutboundRow], map: &mut BTreeMap<String, DbDuplicate>) {
    for row in rows {
        let key = row.resi.trim().to_uppercase();
        if key.is_empty() {
            continue;
        }
        match map.get_mut(&key) {
            Some(existing) => existing.jumlah += 1,
            None => {
                map.insert(
                    key,
                    DbDuplicate {
                        waktu: row.waktu.clone(),
                        id: row.id_penginputan.clone(),
                        ekspedisi: row.ekspedisi.clone(),
                        jumlah: 1,
                    },
                );
            }
        }
    }
}

pub fn build_save_payload(
    session: &OutboundSession,
    waktu: &str,
    id_penginputan: &str,
) -> Value {
    let mut rows: Vec<Value> = Vec::new();
    for (courier, list) in &session.by_courier {
        for resi in list {
            rows.push(json!([waktu, id_penginputan, resi, courier]));
        }
    }
    Value::Array(rows)
}

pub fn build_save_body(
    session: &OutboundSession,
    waktu: &str,
    id_penginputan: &str,
) -> Value {
    json!({
        "action": "simpanDataGudang",
        "payload": build_save_payload(session, waktu, id_penginputan),
    })
}

pub fn check_save_response(status: u16, body: &str) -> Result<(), String> {
    if !(200..300).contains(&status) {
        return Err(format!("Gagal menyimpan data ({status})"));
    }
    let trimmed = body.trim();
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("<!doctype") || lower.starts_with("<html") {
        return Err("Respons simpan berupa halaman HTML, bukan JSON".to_string());
    }
    let parsed: Value = serde_json::from_str(trimmed)
        .map_err(|_| "Respons simpan bukan JSON yang valid".to_string())?;
    if parsed.get("success") == Some(&Value::Bool(true)) {
        return Ok(());
    }
    let message = parsed
        .get("error")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Gagal menyimpan data");
    Err(message.to_string())
}

pub fn build_surat_jalan_html(
    session: &OutboundSession,
    tanggal_label: &str,
    target: &str,
) -> String {
    let mut html = String::new();
    let mut total = 0usize;
    for (courier, list) in &session.by_courier {
        if list.is_empty() || (target != "Semua" && target != courier) {
            continue;
        }
        total += list.len();
        html.push_str(&format!(
            "<h3>{} ({} Paket)</h3><ul>",
            escape_html(courier),
            list.len()
        ));
        for resi in list {
            html.push_str(&format!(
                "<li style=\"margin-bottom:5px;font-family:monospace\">{}</li>",
                escape_html(resi)
            ));
        }
        html.push_str("</ul><hr style=\"border:1px dashed #ccc\">");
    }
    let style = r#"
@page { size: A3; margin: 15mm; }
* { box-sizing: border-box; }
body { font-family: Arial, sans-serif; font-size: 13px; color: #0f172a; padding: 16px; }
h1 { text-align: center; }
ul { column-count: 2; padding-left: 20px; }
.print-hint { text-align: center; margin-top: 16px; }
@media print { .print-hint { display: none !important; } }
"#;
    format!(
        "<!DOCTYPE html><html lang=\"id\"><head><meta charset=\"utf-8\"><title>Surat Jalan</title><style>{style}</style></head><body>\
<h1>SURAT JALAN PENGIRIMAN</h1><p>Tanggal: {}</p><hr>{}<h2>Total Paket Dicetak: {total}</h2>\
<div class=\"print-hint\"><button type=\"button\" onclick=\"window.print()\">Cetak</button></div></body></html>",
        escape_html(tanggal_label),
        html
    )
}

pub fn build_rekap_html(session: &OutboundSession, waktu_label: &str) -> String {
    let mut lines = String::new();
    for (courier, list) in &session.by_courier {
        if list.is_empty() {
            continue;
        }
        lines.push_str(&format!(
            "<p style=\"font-size:16px;margin:5px 0;display:flex;justify-content:space-between\"><span>{}</span><b>{}</b></p>",
            escape_html(courier),
            list.len()
        ));
    }
    let style = r#"
@page { size: 100mm 150mm; margin: 5mm; }
body { font-family: monospace; color: #000; }
.print-hint { text-align: center; margin-top: 16px; }
@media print { .print-hint { display: none !important; } }
"#;
    format!(
        "<!DOCTYPE html><html lang=\"id\"><head><meta charset=\"utf-8\"><title>Rekap Paket</title><style>{style}</style></head><body>\
<div style=\"text-align:center;font-family:monospace\"><h2>REKAP TOTAL HARIAN</h2><p>{}</p><hr style=\"border-top:2px dashed #000\">{}\
<hr style=\"border-top:2px dashed #000\"><h1 style=\"margin:10px 0;font-size:24px\">TOTAL: {}</h1></div>\
<div class=\"print-hint\"><button type=\"button\" onclick=\"window.print()\">Cetak</button></div></body></html>",
        escape_html(waktu_label),
        lines,
        session.total()
    )
}

// ---------------------------------------------------------------------------
// API Supabase REST (baca) + GAS (tulis simpanDataGudang)
// ---------------------------------------------------------------------------

pub struct OutboundApi {
    client: reqwest::Client,
    base: String,
    anon: String,
}

impl OutboundApi {
    pub fn new() -> Result<Self, String> {
        Ok(Self {
            client: http_client()?,
            base: SUPABASE_URL.to_string(),
            anon: SUPABASE_ANON_KEY.to_string(),
        })
    }

    async fn supabase_get(
        &self,
        path: &str,
        query: &[(&str, String)],
        context: &str,
    ) -> Result<Value, String> {
        let url = format!(
            "{}/rest/v1/{}",
            self.base.trim_end_matches('/'),
            path.trim_start_matches('/')
        );
        let resp = self
            .client
            .get(&url)
            .query(query)
            .header("apikey", &self.anon)
            .header("Authorization", format!("Bearer {}", self.anon))
            .header("Accept", "application/json")
            .send()
            .await
            .map_err(|e| friendly_error(context, &e))?;
        let status = resp.status();
        if !status.is_success() {
            return Err(status_error(context, status.as_u16()));
        }
        let text = resp.text().await.map_err(|e| friendly_error(context, &e))?;
        if text.trim().is_empty() {
            return Ok(Value::Null);
        }
        serde_json::from_str(&text)
            .map_err(|e| format!("{context} - respons server tidak valid: {e}"))
    }

    pub async fn fetch_all_paket(&self) -> Result<Vec<OutboundRow>, String> {
        const CHUNK: usize = 1000;
        let mut all = Vec::new();
        let mut offset = 0usize;
        loop {
            let offset_s = offset.to_string();
            let value = self
                .supabase_get(
                    "outbond_paket",
                    &[
                        ("select", "id,\"id_penginputan\",waktu,resi,ekspedisi".to_string()),
                        ("order", "id.desc".to_string()),
                        ("limit", CHUNK.to_string()),
                        ("offset", offset_s),
                    ],
                    "Gagal memuat riwayat paket",
                )
                .await?;
            let rows = parse_outbound_rows(&value)?;
            let count = rows.len();
            all.extend(rows);
            if count < CHUNK {
                break;
            }
            offset += CHUNK;
        }
        Ok(all)
    }

    pub async fn fetch_detail(&self, id_penginputan: &str) -> Result<Vec<OutboundRow>, String> {
        let filter = format!("eq.{id_penginputan}");
        let value = self
            .supabase_get(
                "outbond_paket",
                &[
                    ("select", "id,resi,\"ekspedisi\"".to_string()),
                    ("order", "id.asc".to_string()),
                    ("\"id_penginputan\"", filter),
                ],
                "Gagal memuat detail paket",
            )
            .await?;
        parse_outbound_rows(&value)
    }

    /// Cek resi yang pernah tersimpan di database (tanpa batas hari), per 100 resi.
    pub async fn check_duplicates(
        &self,
        resi: &[String],
    ) -> (BTreeMap<String, DbDuplicate>, bool) {
        let chunks = chunk_resi(resi, 100);
        let mut hasil: BTreeMap<String, DbDuplicate> = BTreeMap::new();
        let mut gagal = false;
        for chunk in chunks {
            if chunk.is_empty() {
                continue;
            }
            let filter = build_dup_filter(&chunk);
            let value = self
                .supabase_get(
                    "outbond_paket",
                    &[
                        (
                            "select",
                            "resi,waktu,\"id_penginputan\",ekspedisi".to_string(),
                        ),
                        ("order", "id.desc".to_string()),
                        ("resi", filter),
                    ],
                    "Gagal memeriksa duplikat paket",
                )
                .await;
            match value {
                Ok(v) => match parse_outbound_rows(&v) {
                    Ok(rows) => record_db_duplicates(&rows, &mut hasil),
                    Err(_) => gagal = true,
                },
                Err(_) => gagal = true,
            }
        }
        (hasil, gagal)
    }

    pub async fn save_batch(&self, body: &Value) -> Result<(), String> {
        let payload = serde_json::to_string(body)
            .map_err(|e| format!("Gagal menyusun data simpan: {e}"))?;
        let resp = self
            .client
            .post(OUTBOUND_GAS_URL)
            .header("Content-Type", "text/plain;charset=utf-8")
            .body(payload)
            .send()
            .await
            .map_err(|e| friendly_error("Gagal menyimpan data paket", &e))?;
        let status = resp.status().as_u16();
        let text = resp
            .text()
            .await
            .map_err(|e| friendly_error("Gagal membaca respons simpan", &e))?;
        check_save_response(status, &text)
    }
}

// ---------------------------------------------------------------------------
// UI
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OutboundView {
    Scanner,
    Riwayat,
}

#[derive(Clone, Debug, PartialEq)]
enum LoadState {
    Loading,
    Ready,
    Failed(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SaveConfirm {
    duplicate: bool,
    db_check_failed: bool,
}

fn start_load_riwayat(mut status: Signal<LoadState>, mut rows: Signal<Vec<OutboundRow>>) {
    status.set(LoadState::Loading);
    spawn(async move {
        let result = match OutboundApi::new() {
            Ok(api) => api.fetch_all_paket().await,
            Err(err) => Err(err),
        };
        match result {
            Ok(list) => {
                rows.set(list);
                status.set(LoadState::Ready);
            }
            Err(err) => status.set(LoadState::Failed(err)),
        }
    });
}

fn start_load_detail(
    id: String,
    mut status: Signal<LoadState>,
    mut rows: Signal<Vec<OutboundRow>>,
) {
    status.set(LoadState::Loading);
    rows.set(Vec::new());
    spawn(async move {
        let result = match OutboundApi::new() {
            Ok(api) => api.fetch_detail(&id).await,
            Err(err) => Err(err),
        };
        match result {
            Ok(list) => {
                rows.set(list);
                status.set(LoadState::Ready);
            }
            Err(err) => status.set(LoadState::Failed(err)),
        }
    });
}

#[component]
pub fn Outbound() -> Element {
    let mut view = use_signal(|| OutboundView::Scanner);

    let mut session = use_signal(OutboundSession::default);
    let mut resi_db = use_signal(BTreeMap::<String, DbDuplicate>::new);
    let mut pengenal = use_signal(load_pengenal);
    let mut pengenal_open = use_signal(|| false);
    let mut p_code = use_signal(String::new);
    let mut p_posisi = use_signal(|| "depan".to_string());
    let mut p_aktif = use_signal(|| true);
    let mut scan_input = use_signal(String::new);
    let mut pengenal_info = use_signal(String::new);

    let mut selected_courier = use_signal(|| None::<String>);
    let mut search_resi = use_signal(String::new);
    let mut pending_delete = use_signal(|| None::<(String, String)>);

    let mut notice = use_signal(|| None::<(bool, String)>);
    let mut save_confirm = use_signal(|| None::<SaveConfirm>);
    let mut checking = use_signal(|| false);
    let mut saving = use_signal(|| false);
    let mut print_target = use_signal(|| "Semua".to_string());

    let riwayat_status = use_signal(|| LoadState::Loading);
    let riwayat_rows = use_signal(Vec::<OutboundRow>::new);
    let mut riwayat_search = use_signal(String::new);
    let mut riwayat_page = use_signal(|| 1usize);
    let mut selected_history = use_signal(|| None::<String>);
    let detail_status = use_signal(|| LoadState::Loading);
    let detail_rows = use_signal(Vec::<OutboundRow>::new);
    let mut detail_search = use_signal(String::new);

    let mut do_scan = move |_: ()| {
        let raw = normalize_resi_input(&scan_input());
        if raw.is_empty() {
            return;
        }
        scan_input.set(String::new());
        let cfg = pengenal();
        let applied = apply_pengenal(&raw, &cfg);
        if applied.dipotong {
            pengenal_info.set(format!(
                "{raw} → {} (pengenal dipotong)",
                applied.resi
            ));
        }
        let resi = applied.resi;
        if resi.is_empty() {
            return;
        }
        let mut ses = session.write();
        match ses.add_scan(&resi) {
            AddScan::Added(_) => {
                drop(ses);
                notice.set(None);
            }
            AddScan::Duplicate => {
                let count = ses.duplicates.get(&resi).copied().unwrap_or(1);
                drop(ses);
                notice.set(Some((
                    false,
                    format!(
                        "Resi dobel: {resi} sudah discan di sesi ini ({count}x). Paket tidak ditambahkan ke rekap; hapus salah satu entri bila perlu."
                    ),
                )));
            }
        }
    };

    let mut do_save_check = move |_: ()| {
        if checking() || saving() {
            return;
        }
        let resi_list = session.peek().all_resi();
        if resi_list.is_empty() {
            notice.set(Some((
                false,
                "Tidak ada data yang perlu disimpan.".to_string(),
            )));
            return;
        }
        checking.set(true);
        spawn(async move {
            let result = match OutboundApi::new() {
                Ok(api) => Some(api.check_duplicates(&resi_list).await),
                Err(err) => {
                    notice.set(Some((false, err)));
                    None
                }
            };
            if let Some((hits, gagal)) = result {
                resi_db.set(hits);
                let dup = session.peek().has_duplicates() || !resi_db.peek().is_empty();
                save_confirm.set(Some(SaveConfirm {
                    duplicate: dup,
                    db_check_failed: gagal,
                }));
            }
            checking.set(false);
        });
    };

    let mut do_save_now = move |_: ()| {
        if saving() {
            return;
        }
        let ses = session();
        if ses.total() == 0 {
            notice.set(Some((
                false,
                "Tidak ada data yang perlu disimpan.".to_string(),
            )));
            return;
        }
        let now = Utc::now();
        let waktu = format_waktu_outbound(now);
        let id = new_id_penginputan(now.timestamp_millis());
        let body = build_save_body(&ses, &waktu, &id);
        saving.set(true);
        save_confirm.set(None);
        spawn(async move {
            let result = match OutboundApi::new() {
                Ok(api) => api.save_batch(&body).await,
                Err(err) => Err(err),
            };
            match result {
                Ok(()) => {
                    session.set(OutboundSession::default());
                    resi_db.set(BTreeMap::new());
                    selected_courier.set(None);
                    search_resi.set(String::new());
                    print_target.set("Semua".to_string());
                    pengenal_info.set(String::new());
                    notice.set(Some((
                        true,
                        "Data berhasil disimpan. Sesi direset untuk pengiriman berikutnya."
                            .to_string(),
                    )));
                }
                Err(err) => {
                    notice.set(Some((false, format!("Gagal menyimpan data: {err}"))));
                }
            }
            saving.set(false);
        });
    };

    let mut open_pengenal = move |_: ()| {
        let cfg = pengenal();
        let kode_empty = cfg.kode.is_empty();
        p_code.set(cfg.kode);
        p_posisi.set(if cfg.posisi == "akhir" {
            "akhir".to_string()
        } else {
            "depan".to_string()
        });
        p_aktif.set(cfg.aktif || kode_empty);
        pengenal_open.set(true);
    };

    let mut save_pengenal_form = move |_: ()| {
        let kode = normalize_pengenal_code(&p_code());
        let aktif = p_aktif();
        if aktif && kode.is_empty() {
            notice.set(Some((
                false,
                "Isi kode pengenal dulu (maks 5 karakter), atau matikan pemotongan."
                    .to_string(),
            )));
            return;
        }
        let cfg = Pengenal {
            aktif,
            kode: kode.clone(),
            posisi: p_posisi(),
        };
        match save_pengenal(&cfg) {
            Ok(()) => {
                let clean = cfg.clone().sanitized();
                pengenal.set(clean.clone());
                pengenal_open.set(false);
                notice.set(Some((
                    true,
                    if clean.aktif {
                        format!(
                            "Pengenal \"{}\" aktif — dipotong dari {} resi sebelum disimpan.",
                            clean.kode,
                            if clean.posisi == "akhir" {
                                "akhir"
                            } else {
                                "depan"
                            }
                        )
                    } else {
                        "Pemotongan pengenal dimatikan. Resi disimpan apa adanya."
                            .to_string()
                    },
                )));
            }
            Err(err) => notice.set(Some((false, err))),
        }
    };

    let mut confirm_delete = move |_: ()| {
        let Some((courier, resi)) = pending_delete() else {
            return;
        };
        let mut ses = session.write();
        ses.remove_resi(&resi);
        let still_there = ses.has_resi(&resi);
        drop(ses);
        if !still_there {
            resi_db.write().remove(&resi.to_uppercase());
            if session.peek().duplicates.get(&resi).is_some() {
                session.write().duplicates.remove(&resi);
            }
        }
        if let Some(sel) = selected_courier() {
            let exists = session
                .peek()
                .by_courier
                .iter()
                .any(|(name, list)| *name == sel && !list.is_empty());
            if !exists {
                selected_courier.set(None);
            }
        }
        let _ = courier;
        pending_delete.set(None);
    };

    let mut print_surat_jalan = move |_: ()| {
        let ses = session();
        if ses.total() == 0 {
            notice.set(Some((
                false,
                "Belum ada paket yang discan untuk dicetak.".to_string(),
            )));
            return;
        }
        let today = now_wib().format("%d/%m/%Y").to_string();
        let html = build_surat_jalan_html(&ses, &today, &print_target());
        match print_html("Surat-Jalan-Paket", &html) {
            Ok(path) => notice.set(Some((
                true,
                format!(
                    "Surat jalan diekspor ke {} dan dibuka di browser.",
                    path.display()
                ),
            ))),
            Err(err) => notice.set(Some((false, err))),
        }
    };

    let mut print_rekap = move |_: ()| {
        let ses = session();
        if ses.total() == 0 {
            notice.set(Some((
                false,
                "Belum ada paket yang discan untuk dicetak.".to_string(),
            )));
            return;
        }
        let now_label = now_wib().format("%d/%m/%Y %H:%M").to_string();
        let html = build_rekap_html(&ses, &now_label);
        match print_html("Rekap-Paket-Harian", &html) {
            Ok(path) => notice.set(Some((
                true,
                format!(
                    "Rekap diekspor ke {} dan dibuka di browser.",
                    path.display()
                ),
            ))),
            Err(err) => notice.set(Some((false, err))),
        }
    };

    let notice_now = notice();
    let ses_now = session();
    let db_now = resi_db();
    let cfg_now = pengenal();
    let save_confirm_now = save_confirm();
    let pending_delete_now = pending_delete();
    let checking_now = checking();
    let saving_now = saving();
    let view_now = view();
    let preview = pengenal_preview(&p_code(), &p_posisi(), p_aktif());

    let body: Element = match view_now {
        OutboundView::Scanner => {
            let courier_entries = ses_now.courier_entries();
            let detail_items: Vec<String> = selected_courier()
                .and_then(|name| {
                    ses_now
                        .by_courier
                        .iter()
                        .find(|(c, _)| *c == name)
                        .map(|(_, list)| list.clone())
                })
                .unwrap_or_default();
            let detail_filter = search_resi().trim().to_uppercase();
            let visible_detail: Vec<String> = detail_items
                .into_iter()
                .filter(|r| detail_filter.is_empty() || r.to_uppercase().contains(&detail_filter))
                .collect();
            let dup_sesi: Vec<(String, usize)> = ses_now
                .duplicates
                .iter()
                .map(|(k, v)| (k.clone(), *v))
                .collect();
            let dup_db: Vec<(String, DbDuplicate)> = db_now
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            let has_dup_panel = !dup_sesi.is_empty() || !dup_db.is_empty();
            let p_code_now = p_code();
            let p_posisi_now = p_posisi();
            let p_aktif_now = p_aktif();
            let print_target_now = print_target();

            rsx! {
                div { class: "doc-col",
                    div { class: "card doc-card",
                        div { class: "doc-card-title", "Area Scanner Barcode" }
                        div { class: "doc-actions",
                            label { class: "field-label", "Pengenal Resi" }
                            button {
                                class: "btn btn-secondary btn-sm",
                                r#type: "button",
                                onclick: move |_| open_pengenal(()),
                                "Atur Pengenal"
                            }
                        }
                        if cfg_now.aktif && !cfg_now.kode.is_empty() {
                            p { class: "m-note",
                                "Pengenal aktif: {cfg_now.kode} · dipotong dari {cfg_now.posisi} sebelum disimpan."
                            }
                        }
                        if !pengenal_info().is_empty() {
                            p { class: "m-note", "{pengenal_info}" }
                        }
                        if pengenal_open() {
                            div { class: "card doc-card pengenal-box",
                                div { class: "doc-card-title", "Setelan Pengenal Resi" }
                                div { class: "field-row",
                                    label { class: "field",
                                        span { class: "field-label", "Kode pengenal (A-Z/0-9, maks 5)" }
                                        input {
                                            class: "input",
                                            r#type: "text",
                                            value: "{p_code_now}",
                                            maxlength: "5",
                                            placeholder: "Contoh: ABC",
                                            oninput: move |evt| {
                                                p_code.set(normalize_pengenal_code(&evt.value()));
                                            },
                                            onkeydown: move |evt| evt.stop_propagation(),
                                        }
                                    }
                                    label { class: "field",
                                        span { class: "field-label", "Posisi" }
                                        div { class: "chip-row",
                                            label { class: "checkbox-row",
                                                input {
                                                    r#type: "radio",
                                                    name: "prefixPos",
                                                    checked: p_posisi_now == "depan",
                                                    onchange: move |_| p_posisi.set("depan".to_string()),
                                                }
                                                "Di depan"
                                            }
                                            label { class: "checkbox-row",
                                                input {
                                                    r#type: "radio",
                                                    name: "prefixPos",
                                                    checked: p_posisi_now == "akhir",
                                                    onchange: move |_| p_posisi.set("akhir".to_string()),
                                                }
                                                "Di akhir"
                                            }
                                        }
                                    }
                                }
                                label { class: "checkbox-row",
                                    input {
                                        r#type: "checkbox",
                                        checked: p_aktif_now,
                                        onchange: move |evt| p_aktif.set(evt.checked()),
                                    }
                                    "Aktifkan pemotongan pengenal"
                                }
                                p { class: "m-note", "{preview}" }
                                div { class: "doc-actions",
                                    button {
                                        class: "btn btn-primary btn-sm",
                                        r#type: "button",
                                        onclick: move |_| save_pengenal_form(()),
                                        "Simpan Pengenal"
                                    }
                                    button {
                                        class: "btn btn-secondary btn-sm",
                                        r#type: "button",
                                        onclick: move |_| pengenal_open.set(false),
                                        "Batal"
                                    }
                                }
                            }
                        }
                        form {
                            class: "doc-inline",
                            onsubmit: move |evt| {
                                evt.prevent_default();
                                do_scan(());
                            },
                            input {
                                class: "input",
                                r#type: "text",
                                value: "{scan_input}",
                                placeholder: "Scan atau ketik resi lalu Enter",
                                autofocus: true,
                                oninput: move |evt| scan_input.set(evt.value()),
                                onkeydown: move |evt| evt.stop_propagation(),
                            }
                            button {
                                class: "btn btn-primary",
                                r#type: "submit",
                                "Tambah"
                            }
                        }
                    }

                    if has_dup_panel {
                        div { class: "card doc-card dup-panel",
                            div { class: "doc-card-title", "Resi Double Terdeteksi" }
                            if !dup_sesi.is_empty() {
                                p { class: "m-note", "Dobel di sesi ini ({dup_sesi.len()}):" }
                                ul {
                                    for (resi, count) in dup_sesi {
                                        li { key: "{resi}", "{resi} — {count}x scan dobel" }
                                    }
                                }
                            }
                            if !dup_db.is_empty() {
                                p { class: "m-note", "Pernah discan ke database ({dup_db.len()}):" }
                                ul {
                                    for (key, dup) in dup_db {
                                        li { key: "{key}",
                                            "{key} — {dup.waktu} · {dup.id} · {dup.ekspedisi}"
                                            if dup.jumlah > 1 {
                                                " ({dup.jumlah}x)"
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    div { class: "card doc-card",
                        div { class: "doc-card-title", "Rekap Sesi Pengiriman" }
                        if courier_entries.is_empty() {
                            div { class: "m-empty", "Belum ada paket yang discan." }
                        } else {
                            div { class: "table-wrap",
                                table { class: "data-table",
                                    thead {
                                        tr {
                                            th { "Ekspedisi" }
                                            th { "Jumlah Paket" }
                                        }
                                    }
                                    tbody {
                                        for (courier, count) in courier_entries.iter() {
                                            {
                                                let cname = courier.clone();
                                                let count = *count;
                                                let is_sel = selected_courier().as_deref() == Some(cname.as_str());
                                                let class = if is_sel { "clickable-row active-row" } else { "clickable-row" };
                                                rsx! {
                                                    tr {
                                                        key: "{courier}",
                                                        class: "{class}",
                                                        onclick: move |_| selected_courier.set(Some(cname.clone())),
                                                        td { "{courier}" }
                                                        td { class: "num", "{count}" }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            p { class: "m-note", "Total semua: {ses_now.total()} paket" }
                        }
                        div { class: "doc-actions",
                            label { class: "field",
                                span { class: "field-label", "Target cetak surat jalan" }
                                select {
                                    class: "select",
                                    value: "{print_target_now}",
                                    onchange: move |evt| print_target.set(evt.value()),
                                    option { value: "Semua", "Semua" }
                                    for (courier, _) in courier_entries.iter() {
                                        option { key: "{courier}", value: "{courier}", "{courier}" }
                                    }
                                }
                            }
                            button {
                                class: "btn btn-secondary btn-sm",
                                r#type: "button",
                                onclick: move |_| print_surat_jalan(()),
                                "Cetak Surat Jalan"
                            }
                            button {
                                class: "btn btn-secondary btn-sm",
                                r#type: "button",
                                onclick: move |_| print_rekap(()),
                                "Cetak Rekap Harian"
                            }
                        }
                        div { class: "doc-actions",
                            button {
                                class: "btn btn-primary",
                                r#type: "button",
                                disabled: checking_now || saving_now,
                                onclick: move |_| do_save_check(()),
                                if checking_now { "Memeriksa..." } else if saving_now { "Menyimpan..." } else { "Simpan & Reset" }
                            }
                        }
                    }

                    if let Some(confirm) = save_confirm_now {
                        div { class: "card doc-card",
                            if confirm.duplicate {
                                div { class: "doc-card-title", "Resi Double Ditemukan" }
                                p { class: "m-note",
                                    "Resi di atas sudah ada di sesi ini atau pernah tersimpan di database. Pilih Lanjut Double untuk tetap menyimpan, atau periksa kembali paket."
                                }
                                if confirm.db_check_failed {
                                    p { class: "field-error", "Pemeriksaan riwayat database gagal — daftar duplikat mungkin belum lengkap." }
                                }
                                div { class: "doc-actions",
                                    button {
                                        class: "btn btn-secondary btn-sm",
                                        r#type: "button",
                                        onclick: move |_| save_confirm.set(None),
                                        "Periksa Kembali Paket"
                                    }
                                    if ses_now.has_duplicates() {
                                        button {
                                            class: "btn btn-secondary btn-sm",
                                            r#type: "button",
                                            onclick: move |_| {
                                                let n = session.write().remove_session_duplicates();
                                                save_confirm.set(None);
                                                notice.set(Some((true, format!("{n} resi duplikat sesi dihapus."))));
                                            },
                                            "Hapus Duplikat Sesi"
                                        }
                                    }
                                    button {
                                        class: "btn btn-primary btn-sm",
                                        r#type: "button",
                                        disabled: saving_now,
                                        onclick: move |_| do_save_now(()),
                                        "Lanjut Double"
                                    }
                                }
                            } else {
                                div { class: "doc-card-title", "Konfirmasi Simpan" }
                                p { class: "m-note",
                                    "Apakah pengiriman sesi ini sudah selesai? Data akan direkap lalu di-reset."
                                }
                                if confirm.db_check_failed {
                                    p { class: "field-error", "Catatan: pemeriksaan riwayat database gagal, resi dobel lama belum terverifikasi." }
                                }
                                div { class: "doc-actions",
                                    button {
                                        class: "btn btn-secondary btn-sm",
                                        r#type: "button",
                                        onclick: move |_| save_confirm.set(None),
                                        "Batal"
                                    }
                                    button {
                                        class: "btn btn-primary btn-sm",
                                        r#type: "button",
                                        disabled: saving_now,
                                        onclick: move |_| do_save_now(()),
                                        "Simpan Sekarang"
                                    }
                                }
                            }
                        }
                    }

                    if let Some(sel) = selected_courier() {
                        div { class: "card doc-card",
                            div { class: "doc-card-title", "Daftar Resi: {sel}" }
                            div { class: "doc-inline",
                                input {
                                    class: "input",
                                    r#type: "text",
                                    value: "{search_resi}",
                                    placeholder: "Cari resi di daftar ini...",
                                    oninput: move |evt| search_resi.set(evt.value()),
                                    onkeydown: move |evt| evt.stop_propagation(),
                                }
                                button {
                                    class: "btn btn-secondary btn-sm",
                                    r#type: "button",
                                    onclick: move |_| selected_courier.set(None),
                                    "Tutup"
                                }
                            }
                            if visible_detail.is_empty() {
                                div { class: "m-empty", "Tidak ada resi pada daftar ini." }
                            } else {
                                div { class: "resi-list",
                                    for resi in visible_detail {
                                        {
                                            let rkey = resi.clone();
                                            let dup_sesi_n = ses_now.duplicates.get(&rkey).copied().unwrap_or(0);
                                            let dup_db_entry = db_now.get(&rkey.to_uppercase()).cloned();
                                            let has_dup = dup_sesi_n > 0 || dup_db_entry.is_some();
                                            let db_badge = dup_db_entry
                                                .as_ref()
                                                .map(|d| format!("PERNAH DISCAN {}", d.waktu));
                                            let card_class = if has_dup { "resi-card dobel" } else { "resi-card" };
                                            let courier_del = sel.clone();
                                            let resi_del = rkey.clone();
                                            rsx! {
                                                div { key: "{rkey}", class: "{card_class}",
                                                    div { class: "resi-info",
                                                        span { class: "resi-text", "{rkey}" }
                                                        if dup_sesi_n > 0 {
                                                            span { class: "dup-badge", "DOBEL {dup_sesi_n}x SESI INI" }
                                                        }
                                                        if let Some(label) = db_badge {
                                                            span { class: "dup-badge", "{label}" }
                                                        }
                                                    }
                                                    button {
                                                        class: "btn btn-danger btn-sm",
                                                        r#type: "button",
                                                        onclick: move |_| pending_delete.set(Some((courier_del.clone(), resi_del.clone()))),
                                                        "Hapus"
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    if let Some((_, resi)) = pending_delete_now {
                        div { class: "doc-notice err", role: "alert",
                            span { "Yakin ingin menghapus resi {resi} dari sesi ini?" }
                            button {
                                class: "btn btn-secondary btn-sm",
                                r#type: "button",
                                onclick: move |_| pending_delete.set(None),
                                "Batal"
                            }
                            button {
                                class: "btn btn-danger btn-sm",
                                r#type: "button",
                                onclick: move |_| confirm_delete(()),
                                "Hapus"
                            }
                        }
                    }
                }
            }
        }
        OutboundView::Riwayat => {
            let status_now = riwayat_status();
            let rows_now = riwayat_rows();
            let search_now = riwayat_search().trim().to_string();
            let content: Element = match status_now {
                LoadState::Loading => rsx! {
                    div { class: "state-panel",
                        div { class: "spinner" }
                        p { "Memuat riwayat paket dari Supabase..." }
                    }
                },
                LoadState::Failed(message) => rsx! {
                    div { class: "state-panel error", role: "alert",
                        p { class: "state-title", "Gagal memuat riwayat" }
                        p { "{message}" }
                        button {
                            class: "btn btn-primary",
                            r#type: "button",
                            onclick: move |_| start_load_riwayat(riwayat_status, riwayat_rows),
                            "Coba lagi"
                        }
                    }
                },
                LoadState::Ready => {
                    let selected = selected_history();
                    let detail_panel: Option<Element> = selected.map(|id| {
                        let d_status = detail_status();
                        let d_rows = detail_rows();
                        let d_q = detail_search().trim().to_uppercase();
                        let visible: Vec<OutboundRow> = d_rows
                            .iter()
                            .filter(|r| {
                                d_q.is_empty()
                                    || r.resi.to_uppercase().contains(&d_q)
                                    || r.ekspedisi.to_uppercase().contains(&d_q)
                            })
                            .cloned()
                            .collect();
                        let id_retry = id.clone();
                        rsx! {
                            div { class: "card doc-card",
                                div { class: "doc-actions",
                                    div { class: "doc-card-title", "Detail Sesi: {id}" }
                                    button {
                                        class: "btn btn-secondary btn-sm",
                                        r#type: "button",
                                        onclick: move |_| selected_history.set(None),
                                        "Tutup Detail"
                                    }
                                }
                                match d_status {
                                    LoadState::Loading => rsx! {
                                        div { class: "state-panel", div { class: "spinner" } p { "Memuat detail paket..." } }
                                    },
                                    LoadState::Failed(message) => rsx! {
                                        div { class: "state-panel error", role: "alert",
                                            p { "{message}" }
                                            button {
                                                class: "btn btn-primary",
                                                r#type: "button",
                                                onclick: move |_| start_load_detail(id_retry.clone(), detail_status, detail_rows),
                                                "Coba lagi"
                                            }
                                        }
                                    },
                                    LoadState::Ready => rsx! {
                                        div { class: "doc-inline",
                                            input {
                                                class: "input",
                                                r#type: "text",
                                                value: "{detail_search}",
                                                placeholder: "Cari resi atau ekspedisi...",
                                                oninput: move |evt| detail_search.set(evt.value()),
                                                onkeydown: move |evt| evt.stop_propagation(),
                                            }
                                        }
                                        if visible.is_empty() {
                                            div { class: "m-empty", "Data tidak ditemukan." }
                                        } else {
                                            div { class: "table-wrap",
                                                table { class: "data-table",
                                                    thead { tr { th { "Ekspedisi" } th { "Resi" } } }
                                                    tbody {
                                                        for item in visible {
                                                            tr { key: "{item.resi}-{item.id}",
                                                                td { "{item.ekspedisi}" }
                                                                td { "{item.resi}" }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    },
                                }
                            }
                        }
                    });

                    let list_content: Element = if !search_now.is_empty() {
                        let hits = filter_riwayat_rows(&rows_now, &search_now);
                        if hits.is_empty() {
                            rsx! { div { class: "m-empty", "Tidak ditemukan." } }
                        } else {
                            rsx! {
                                div { class: "table-wrap",
                                    table { class: "data-table",
                                        thead { tr { th { "Tanggal" } th { "Jam" } th { "Paket" } th { "Sesi" } } }
                                        tbody {
                                            for row in hits.iter() {
                                                {
                                                    let (tgl, jam) = pecah_waktu(&row.waktu);
                                                    let id = row.id_penginputan.clone();
                                                    let id_click = id.clone();
                                                    let line = format!("{} · {}", row.resi, row.ekspedisi);
                                                    rsx! {
                                                        tr { key: "{row.id}",
                                                            class: "clickable-row",
                                                            onclick: move |_| {
                                                                selected_history.set(Some(id_click.clone()));
                                                                start_load_detail(id_click.clone(), detail_status, detail_rows);
                                                            },
                                                            td { "{tgl}" }
                                                            td { "{jam}" }
                                                            td { "{line}" }
                                                            td { "{id}" }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    } else {
                        let groups = group_riwayat(&rows_now);
                        let per_page = 50usize;
                        let total = groups.len();
                        let max_page = ((total + per_page - 1) / per_page).max(1);
                        let page = riwayat_page().clamp(1, max_page);
                        let start = (page - 1) * per_page;
                        let slice: Vec<RiwayatGroup> =
                            groups.into_iter().skip(start).take(per_page).collect();
                        if total == 0 {
                            rsx! { div { class: "m-empty", "Belum ada riwayat." } }
                        } else {
                            rsx! {
                                div { class: "table-wrap",
                                    table { class: "data-table",
                                        thead { tr { th { "Tanggal" } th { "Jam" } th { "Ringkasan" } } }
                                        tbody {
                                            for g in slice {
                                                {
                                                    let (tgl, jam) = pecah_waktu(&g.waktu);
                                                    let id = g.id.clone();
                                                    let id_click = id.clone();
                                                    let ringkasan = g.ringkasan.clone();
                                                    rsx! {
                                                        tr { key: "{id}",
                                                            class: "clickable-row",
                                                            onclick: move |_| {
                                                                selected_history.set(Some(id_click.clone()));
                                                                start_load_detail(id_click.clone(), detail_status, detail_rows);
                                                            },
                                                            td { "{tgl}" }
                                                            td { "{jam}" }
                                                            td { "{ringkasan}" }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                                div { class: "doc-actions",
                                    button {
                                        class: "btn btn-secondary btn-sm",
                                        r#type: "button",
                                        disabled: page <= 1,
                                        onclick: move |_| riwayat_page.set(page.saturating_sub(1)),
                                        "Sebelumnya"
                                    }
                                    span { class: "m-note", "Hal {page}/{max_page} · {total} sesi" }
                                    button {
                                        class: "btn btn-secondary btn-sm",
                                        r#type: "button",
                                        disabled: page >= max_page,
                                        onclick: move |_| riwayat_page.set(page + 1),
                                        "Berikutnya"
                                    }
                                }
                            }
                        }
                    };

                    rsx! {
                        div { class: "doc-col",
                            {detail_panel}
                            div { class: "card doc-card",
                                div { class: "doc-card-title", "Riwayat Pengiriman" }
                                div { class: "doc-inline",
                                    input {
                                        class: "input",
                                        r#type: "text",
                                        value: "{riwayat_search}",
                                        placeholder: "Cari resi, ekspedisi, atau ID sesi...",
                                        oninput: move |evt| {
                                            riwayat_search.set(evt.value());
                                            riwayat_page.set(1);
                                        },
                                        onkeydown: move |evt| evt.stop_propagation(),
                                    }
                                    button {
                                        class: "btn btn-secondary btn-sm",
                                        r#type: "button",
                                        onclick: move |_| start_load_riwayat(riwayat_status, riwayat_rows),
                                        "Muat ulang"
                                    }
                                }
                                {list_content}
                            }
                        }
                    }
                }
            };
            content
        }
    };

    rsx! {
        div { class: "tool-doc tool-outbound",
            p { class: "m-sub",
                "Scanner paket keluar: scan resi, cek dobel sesi & database, simpan sesi lewat bridge GAS, dan lihat riwayat pengiriman dari Supabase."
            }
            div { class: "toolbar",
                div { class: "chip-row",
                    button {
                        class: if view() == OutboundView::Scanner { "chip active" } else { "chip" },
                        r#type: "button",
                        onclick: move |_| view.set(OutboundView::Scanner),
                        "Scanner"
                    }
                    button {
                        class: if view() == OutboundView::Riwayat { "chip active" } else { "chip" },
                        r#type: "button",
                        onclick: move |_| {
                            view.set(OutboundView::Riwayat);
                            selected_history.set(None);
                            start_load_riwayat(riwayat_status, riwayat_rows);
                        },
                        "Riwayat"
                    }
                }
            }
            if let Some((ok, text)) = notice_now {
                div { class: if ok { "doc-notice ok" } else { "doc-notice err" }, role: if ok { "status" } else { "alert" },
                    span { "{text}" }
                    button {
                        class: "btn btn-ghost btn-sm",
                        r#type: "button",
                        onclick: move |_| notice.set(None),
                        "Tutup"
                    }
                }
            }
            {body}
        }
    }
}

fn normalize_resi_input(raw: &str) -> String {
    raw.trim().to_uppercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pengenal(kode: &str, posisi: &str) -> Pengenal {
        Pengenal {
            aktif: true,
            kode: kode.to_string(),
            posisi: posisi.to_string(),
        }
    }

    #[test]
    fn normalize_pengenal_only_alnum_upper_max_five() {
        assert_eq!(normalize_pengenal_code("ab-c12d9"), "ABC12");
        assert_eq!(normalize_pengenal_code("   "), "");
        assert_eq!(normalize_pengenal_code("äbc"), "BC");
        assert_eq!(normalize_pengenal_code("a"), "A");
        assert_eq!(normalize_pengenal_code("abcde"), "ABCDE");
    }

    #[test]
    fn apply_pengenal_prefix_suffix_and_no_cut_cases() {
        let cfg = pengenal("ABC", "depan");
        let r = apply_pengenal("abc12345", &cfg);
        assert_eq!(r.resi, "12345");
        assert!(r.dipotong);

        let end = apply_pengenal("12345abc", &pengenal("ABC", "akhir"));
        assert_eq!(end.resi, "12345");
        assert!(end.dipotong);

        // kode tidak cocok / hasil kosong / nonaktif / kode kosong -> utuh
        let same = apply_pengenal("12345", &cfg);
        assert_eq!(same.resi, "12345");
        assert!(!same.dipotong);
        assert!(!apply_pengenal("ABC", &cfg).dipotong);
        assert!(!apply_pengenal("abc", &cfg).dipotong);
        let off = pengenal("ABC", "depan");
        let off = Pengenal {
            aktif: false,
            ..off
        };
        assert!(!apply_pengenal("ABC123", &off).dipotong);
        let empty = pengenal("", "depan");
        assert!(!apply_pengenal("ABC123", &empty).dipotong);
        // hanya potong di posisi yang dipilih
        assert!(!apply_pengenal("123ABC", &cfg).dipotong);
        // non-ASCII tidak panic
        let non_ascii = apply_pengenal("ééABC", &cfg);
        assert!(!non_ascii.dipotong);
        assert_eq!(non_ascii.resi, "ééABC");
    }

    #[test]
    fn pengenal_preview_shows_example_and_disabled_note() {
        assert!(pengenal_preview("", "depan", true).contains("Isi kode"));
        assert_eq!(
            pengenal_preview("abc", "depan", true),
            "Contoh: ABC1234567890 → 1234567890"
        );
        assert_eq!(
            pengenal_preview("ABC", "akhir", false),
            "Contoh: 1234567890ABC → 1234567890 (pemotongan nonaktif — resi disimpan utuh)"
        );
    }

    #[test]
    fn detect_courier_and_session_duplicates() {
        assert_eq!(detect_courier("SHPE001"), "POS Indonesia");
        assert_eq!(detect_courier("SPX001"), "Shopee Express");
        assert_eq!(detect_courier("CM001"), "JNE");
        assert_eq!(detect_courier("123456789012345"), "JNE");
        assert_eq!(detect_courier("12345678901234"), "Lainnya");
        assert_eq!(detect_courier("IDS001"), "ID Express");
        assert_eq!(detect_courier("JX001"), "J&T");
        assert_eq!(detect_courier("JT001"), "J&T");
        assert_eq!(detect_courier("00123"), "SiCepat");
        assert_eq!(detect_courier("XYZ"), "Lainnya");

        let mut ses = OutboundSession::default();
        assert_eq!(
            ses.add_scan("SPX001"),
            AddScan::Added("Shopee Express".to_string())
        );
        assert_eq!(
            ses.add_scan("JT001"),
            AddScan::Added("J&T".to_string())
        );
        assert_eq!(
            ses.add_scan("SPX002"),
            AddScan::Added("Shopee Express".to_string())
        );
        assert_eq!(ses.add_scan("SPX001"), AddScan::Duplicate);
        assert_eq!(ses.duplicates.get("SPX001"), Some(&1));
        assert_eq!(ses.add_scan("SPX001"), AddScan::Duplicate);
        assert_eq!(ses.duplicates.get("SPX001"), Some(&2));
        assert_eq!(ses.total(), 3);
        assert_eq!(ses.all_resi(), vec!["SPX001", "SPX002", "JT001"]);
        assert_eq!(
            ses.courier_entries(),
            vec![
                ("Shopee Express".to_string(), 2),
                ("J&T".to_string(), 1)
            ]
        );

        assert!(ses.remove_resi("SPX001"));
        assert!(!ses.has_resi("SPX001"));
        assert_eq!(ses.duplicates.len(), 0);
        assert_eq!(ses.total(), 2);
        assert!(!ses.remove_resi("tidak-ada"));

        // hapus duplikat sesi
        let mut ses2 = OutboundSession::default();
        ses2.add_scan("JNE1");
        ses2.add_scan("JNE1");
        ses2.add_scan("JNE2");
        assert_eq!(ses2.remove_session_duplicates(), 1);
        assert!(!ses2.has_resi("JNE1"));
        assert!(ses2.has_resi("JNE2"));
        assert!(!ses2.has_duplicates());
        assert_eq!(ses2.total(), 1);
    }

    #[test]
    fn build_save_payload_and_body_match_contract() {
        let mut ses = OutboundSession::default();
        ses.add_scan("SPX001");
        ses.add_scan("JT002");
        ses.add_scan("SPX001"); // duplikat tidak masuk payload

        let payload = build_save_payload(&ses, "30-12-2026, 10:15", "TRX-123");
        assert_eq!(
            payload,
            json!([
                ["30-12-2026, 10:15", "TRX-123", "SPX001", "Shopee Express"],
                ["30-12-2026, 10:15", "TRX-123", "JT002", "J&T"]
            ])
        );
        let body = build_save_body(&ses, "30-12-2026, 10:15", "TRX-123");
        assert_eq!(body["action"], json!("simpanDataGudang"));
        assert_eq!(body["payload"], payload);
        assert_eq!(new_id_penginputan(123), "TRX-123");
    }

    #[test]
    fn waktu_format_and_split_handles_wib_and_variants() {
        let utc = DateTime::parse_from_rfc3339("2026-12-30T17:05:00Z")
            .expect("valid")
            .with_timezone(&Utc);
        assert_eq!(format_waktu_outbound(utc), "31-12-2026, 00:05");
        assert_eq!(pecah_waktu("30-12-2026, 10:15"), ("30-12-2026".into(), "10:15".into()));
        assert_eq!(pecah_waktu("30-12-2026 10:15"), ("30-12-2026".into(), "10:15".into()));
        assert_eq!(pecah_waktu(""), ("-".into(), "-".into()));
        assert_eq!(pecah_waktu("30-12-2026"), ("30-12-2026".into(), "-".into()));
        assert_eq!(pecah_waktu(" , "), ("-".into(), "-".into()));
    }

    #[test]
    fn group_riwayat_filter_and_parse_rows() {
        let rows = parse_outbound_rows(&json!([
            { "id": 5, "id_penginputan": "TRX-2", "waktu": "30-12-2026, 10:00", "resi": "SPX001", "ekspedisi": "Shopee Express" },
            { "id": 4, "id_penginputan": "TRX-2", "waktu": "30-12-2026, 09:59", "resi": "JT002", "ekspedisi": "J&T" },
            { "id": 3, "id_penginputan": "TRX-2", "waktu": "30-12-2026, 09:58", "resi": "JT003", "ekspedisi": "J&T" },
            { "id": 2, "id_penginputan": "TRX-1", "waktu": "29-12-2026, 15:00", "resi": "SPX009", "ekspedisi": null },
            { "id": 1, "id_penginputan": null, "waktu": null, "resi": null, "ekspedisi": null }
        ]))
        .expect("parse");
        assert_eq!(rows.len(), 5);
        assert_eq!(rows[3].ekspedisi, "");
        assert!(parse_outbound_rows(&json!({})).is_err());

        let groups = group_riwayat(&rows);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].id, "TRX-2");
        assert_eq!(groups[0].waktu, "30-12-2026, 10:00");
        assert_eq!(groups[0].jumlah, 3);
        assert_eq!(groups[0].jumlah_ekspedisi, 2);
        assert_eq!(groups[0].ringkasan, "3 paket · 2 ekspedisi");
        assert_eq!(groups[1].id, "TRX-1");
        assert_eq!(groups[1].jumlah_ekspedisi, 0);

        let hits = filter_riwayat_rows(&rows, "jt00");
        assert_eq!(hits.len(), 2);
        assert!(filter_riwayat_rows(&rows, "trx-1").iter().all(|r| r.id_penginputan == "TRX-1"));
        assert_eq!(filter_riwayat_rows(&rows, "  ").len(), rows.len());
        assert!(filter_riwayat_rows(&rows, "tidak-ada").is_empty());
    }

    #[test]
    fn duplicate_db_helpers_sanitize_filter_and_record() {
        assert_eq!(sanitize_in_value("A\"B\\C"), "ABC");
        assert_eq!(
            build_dup_filter(&["A\"1".into(), "B\\2".into()]),
            "in.(\"A1\",\"B2\")"
        );
        let chunks = chunk_resi(
            &["A".into(), "B".into(), "A".into(), "C".into(), "D".into()],
            2,
        );
        assert_eq!(
            chunks,
            vec![
                vec!["A".to_string(), "B".to_string()],
                vec!["C".to_string(), "D".to_string()]
            ]
        );

        let rows = vec![
            OutboundRow {
                id: 2,
                id_penginputan: "TRX-1".into(),
                waktu: "30-12-2026, 10:00".into(),
                resi: "spx001".into(),
                ekspedisi: "Shopee Express".into(),
            },
            OutboundRow {
                id: 1,
                id_penginputan: "TRX-0".into(),
                waktu: "01-12-2026, 08:00".into(),
                resi: "SPX001".into(),
                ekspedisi: "Shopee Express".into(),
            },
        ];
        let mut map = BTreeMap::new();
        record_db_duplicates(&rows, &mut map);
        let hit = map.get("SPX001").expect("duplikat");
        assert_eq!(hit.waktu, "30-12-2026, 10:00");
        assert_eq!(hit.id, "TRX-1");
        assert_eq!(hit.jumlah, 2);
    }

    #[test]
    fn check_save_response_handles_status_and_body() {
        assert!(check_save_response(200, r#"{"success":true,"data":{"inserted":2}}"#).is_ok());
        assert!(check_save_response(200, r#"{"success":false,"error":"Payload kosong"}"#)
            .err()
            .expect("error")
            .contains("Payload kosong"));
        assert!(check_save_response(200, "<!DOCTYPE html><html></html>").is_err());
        assert!(check_save_response(200, "bukan json").is_err());
        assert!(check_save_response(500, "").unwrap_err().contains("500"));
        assert!(check_save_response(200, r#"{"success":false}"#).is_err());
    }

    #[test]
    fn print_html_builders_escape_user_text() {
        let mut ses = OutboundSession::default();
        ses.by_courier.push((
            "Kurir <b>&\"".to_string(),
            vec!["RESI<1>&'\"".to_string()],
        ));
        let surat = build_surat_jalan_html(&ses, "30/12/2026 <x>", "Semua");
        assert!(surat.contains("Kurir &lt;b&gt;&amp;&quot;"));
        assert!(surat.contains("RESI&lt;1&gt;&amp;&#39;&quot;"));
        assert!(surat.contains("30/12/2026 &lt;x&gt;"));
        assert!(!surat.contains("Kurir <b>"));
        assert!(surat.contains("Total Paket Dicetak: 1"));

        let filtered = build_surat_jalan_html(&ses, "30/12/2026", "Lain");
        assert!(filtered.contains("Total Paket Dicetak: 0"));

        let rekap = build_rekap_html(&ses, "30/12/2026 10:00");
        assert!(rekap.contains("Kurir &lt;b&gt;&amp;&quot;"));
        assert!(rekap.contains("TOTAL: 1"));
        assert!(!rekap.contains("Kurir <b>"));
    }

    #[test]
    fn pengenal_default_sanitized() {
        let cfg = Pengenal {
            aktif: true,
            kode: "ab-c12d".into(),
            posisi: "aneh".into(),
        }
        .sanitized();
        assert_eq!(cfg.kode, "ABC12");
        assert_eq!(cfg.posisi, "depan");
        let akhir = Pengenal {
            aktif: true,
            kode: "xy".into(),
            posisi: "akhir".into(),
        }
        .sanitized();
        assert_eq!(akhir.posisi, "akhir");
        assert!(Pengenal::default().kode.is_empty());
        assert!(!Pengenal::default().aktif);
    }
}
