use std::collections::BTreeMap;
use std::path::Path;

use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::core::date::{format_ymd_long, parse_ymd, today_wib};
use crate::core::print::{escape_html, print_html};
use crate::core::storage::{app_data_dir, read_file_in, write_file_in};
use crate::tools::dak::{format_rupiah_dak, format_rupiah_input, parse_rupiah};
use crate::tools::faktur::format_int_dots;

pub const SPPD_FILE: &str = "sppd.json";
pub const WALLETS: [&str; 4] = ["Bank", "QRIS", "Kas", "E-Money"];
pub const BUDGET_POS: [&str; 8] = [
    "Penginapan",
    "Sewa Transport",
    "Transport Umum",
    "Uang Saku",
    "Kas Kecil",
    "BBM & Tol",
    "E-Money",
    "Operasional Lain",
];
pub const EXPENSE_CATEGORIES: [&str; 7] = [
    "Penginapan",
    "Konsumsi",
    "Operasional",
    "Uang Saku",
    "Kas Kecil",
    "BBM & Tol",
    "Lainnya",
];
pub const EVENT_STATUSES: [&str; 6] = [
    "draft",
    "diajukan",
    "berjalan",
    "disetujui",
    "selesai",
    "dibatalkan",
];
pub const SPPD_STATUSES: [&str; 4] = ["draft", "diajukan", "disetujui", "selesai"];

/// 24 template checklist bawaan, sama persis dengan `builtinChecklist()` web (`js/store.js`).
pub const BUILTIN_CHECKLIST: [(&str, &str, &str); 24] = [
    ("ckt-01", "Dokumen", "SPPD dibuat (no surat, tujuan, kegiatan)"),
    ("ckt-02", "Dokumen", "SPPD disetujui atasan"),
    ("ckt-03", "Dokumen", "Data instansi & NIP lengkap"),
    ("ckt-04", "Dokumen", "Dokumen pendukung (undangan/surat tugas)"),
    ("ckt-05", "Dokumen", "Brosur / daftar peserta dibawa"),
    ("ckt-06", "Dokumen", "Kontak narahubung dicatat"),
    ("ckt-07", "Logistik", "Transportasi dipesan"),
    ("ckt-08", "Logistik", "Penginapan dipesan"),
    ("ckt-09", "Logistik", "Produk / stok booth disiapkan"),
    ("ckt-10", "Logistik", "Perlengkapan display & meja"),
    ("ckt-11", "Logistik", "Katering / konsumsi kru diatur"),
    ("ckt-12", "Logistik", "Alat tulis & kartu nama"),
    ("ckt-13", "Keberangkatan", "Cek tiket & boarding pass"),
    ("ckt-14", "Keberangkatan", "Uang kas harian disiapkan"),
    ("ckt-15", "Keberangkatan", "Peralatan dicek (laptop/listrik)"),
    ("ckt-16", "Keberangkatan", "Stok dikemas & dihitung"),
    ("ckt-17", "Keberangkatan", "Kontak panitia lokal dikonfirmasi"),
    ("ckt-18", "Keberangkatan", "Berangkat tepat waktu"),
    ("ckt-19", "Laporan", "Catat penjualan harian"),
    ("ckt-20", "Laporan", "Catat pengeluaran"),
    ("ckt-21", "Laporan", "Kumpulkan bukti / kwitansi"),
    ("ckt-22", "Laporan", "Rekap transportasi"),
    ("ckt-23", "Laporan", "Laporan penggunaan uang disusun"),
    ("ckt-24", "Laporan", "Saldo disetor & laporan diserahkan"),
];

// ---------------------------------------------------------------------------
// Model data — bentuk JSON sama dengan `sppd_toolbox_db_v2` web (store.js)
// ---------------------------------------------------------------------------

fn default_settings() -> Value {
    json!({
        "nama": "",
        "instansi": "",
        "tarifKm": 4500,
        "folderDriveId": "",
        "catatanIntegrasi": "",
    })
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub nama: String,
    #[serde(default)]
    pub jenis: String,
    #[serde(default)]
    pub lokasi: String,
    #[serde(default)]
    pub tanggal_mulai: String,
    #[serde(default)]
    pub tanggal_selesai: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub peran_pic: String,
    #[serde(default)]
    pub catatan: String,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub updated_at: String,
    #[serde(default)]
    pub user_id: String,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BudgetItem {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub kategori: String,
    #[serde(default)]
    pub alokasi: f64,
    #[serde(default)]
    pub ket: String,
    #[serde(default)]
    pub wallet: String,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Sppd {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub event_id: String,
    #[serde(default)]
    pub no_surat: String,
    #[serde(default)]
    pub tanggal_terbit: String,
    #[serde(default)]
    pub tujuan: String,
    #[serde(default)]
    pub kegiatan: String,
    #[serde(default)]
    pub instansi: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub dana_awal: f64,
    #[serde(default)]
    pub realisasi: f64,
    #[serde(default)]
    pub tampilkan_realisasi: bool,
    #[serde(default)]
    pub link_dokumen: String,
    #[serde(default)]
    pub catatan: String,
    #[serde(default)]
    pub budget: Vec<BudgetItem>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Expense {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub event_id: String,
    #[serde(default)]
    pub kategori: String,
    #[serde(default)]
    pub tanggal: String,
    #[serde(default)]
    pub deskripsi: String,
    #[serde(default)]
    pub jumlah: f64,
    #[serde(default)]
    pub wallet: String,
    #[serde(default)]
    pub bukti_drive_id: String,
    #[serde(default)]
    pub bukti_link: String,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChecklistTemplate {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub user_id: String,
    #[serde(default)]
    pub kategori: String,
    #[serde(default)]
    pub nama: String,
    #[serde(default)]
    pub urutan: i64,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChecklistItem {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub user_id: String,
    #[serde(default)]
    pub event_id: String,
    #[serde(default)]
    pub template_id: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub updated_at: String,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

pub fn builtin_checklist_templates() -> Vec<ChecklistTemplate> {
    BUILTIN_CHECKLIST
        .iter()
        .enumerate()
        .map(|(i, (id, kategori, nama))| ChecklistTemplate {
            id: (*id).to_string(),
            user_id: "u1".to_string(),
            kategori: (*kategori).to_string(),
            nama: (*nama).to_string(),
            urutan: (i + 1) as i64,
            extra: BTreeMap::new(),
        })
        .collect()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SppdDb {
    #[serde(default)]
    pub events: Vec<Event>,
    #[serde(default)]
    pub sppd: Vec<Sppd>,
    #[serde(default)]
    pub transports: Vec<Value>,
    #[serde(default)]
    pub products: Vec<Value>,
    #[serde(default)]
    pub event_products: Vec<Value>,
    #[serde(default)]
    pub sales: Vec<Value>,
    #[serde(default)]
    pub expenses: Vec<Expense>,
    #[serde(default)]
    pub milestones: Vec<Value>,
    #[serde(default)]
    pub kas_adj: Vec<Value>,
    #[serde(default)]
    pub dana_cair: Vec<Value>,
    #[serde(default)]
    pub prep_items: Vec<Value>,
    #[serde(default)]
    pub checklist_templates: Vec<ChecklistTemplate>,
    #[serde(default)]
    pub checklist_items: Vec<ChecklistItem>,
    #[serde(default)]
    pub item_cats: Vec<Value>,
    #[serde(default)]
    pub item_templates: Vec<Value>,
    #[serde(default = "default_settings")]
    pub settings: Value,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

impl Default for SppdDb {
    fn default() -> Self {
        Self {
            events: Vec::new(),
            sppd: Vec::new(),
            transports: Vec::new(),
            products: Vec::new(),
            event_products: Vec::new(),
            sales: Vec::new(),
            expenses: Vec::new(),
            milestones: Vec::new(),
            kas_adj: Vec::new(),
            dana_cair: Vec::new(),
            prep_items: Vec::new(),
            checklist_templates: builtin_checklist_templates(),
            checklist_items: Vec::new(),
            item_cats: Vec::new(),
            item_templates: Vec::new(),
            settings: default_settings(),
            extra: BTreeMap::new(),
        }
    }
}

// ---------------------------------------------------------------------------
// Logika murni
// ---------------------------------------------------------------------------

pub fn wallet_key(raw: &str) -> &'static str {
    match raw.trim() {
        "Bank" => "Bank",
        "QRIS" => "QRIS",
        "E-Money" => "E-Money",
        _ => "Kas",
    }
}

/// Komponen `E-Money` selalu masuk wallet E-Money; lainnya mengikuti pilihan (default Kas).
pub fn budget_wallet(kategori: &str, wallet: &str) -> &'static str {
    if kategori.trim() == "E-Money" {
        "E-Money"
    } else {
        wallet_key(wallet)
    }
}

pub fn new_id(prefix: &str) -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let millis = chrono::Utc::now().timestamp_millis() as u64;
    format!("{prefix}-{millis:x}-{n:x}")
}

pub fn event_status_label(status: &str) -> &'static str {
    match status {
        "draft" => "Draft",
        "diajukan" => "Diajukan",
        "berjalan" => "Berjalan",
        "disetujui" => "Disetujui",
        "selesai" => "Selesai",
        "dibatalkan" => "Dibatalkan",
        _ => "Draft",
    }
}

pub fn sppd_status_label(status: &str) -> &'static str {
    match status {
        "draft" => "Draft",
        "diajukan" => "Diajukan",
        "disetujui" => "Disetujui",
        "selesai" => "Selesai",
        _ => "Draft",
    }
}

pub fn format_uang(v: f64) -> String {
    format_rupiah_dak(v)
}

pub fn format_uang_input(v: f64) -> String {
    if !v.is_finite() {
        return String::new();
    }
    format_int_dots(v.round() as i64)
}

fn valid_optional_date(raw: &str) -> bool {
    raw.trim().is_empty() || parse_ymd(raw).is_some()
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct EventDraft {
    pub nama: String,
    pub lokasi: String,
    pub jenis: String,
    pub peran_pic: String,
    pub tanggal_mulai: String,
    pub tanggal_selesai: String,
    pub status: String,
    pub catatan: String,
}

pub fn validate_event_draft(draft: &EventDraft) -> Result<(), String> {
    if draft.nama.trim().is_empty() {
        return Err("Nama event/tugas wajib diisi.".to_string());
    }
    if !valid_optional_date(&draft.tanggal_mulai) {
        return Err("Tanggal mulai tidak valid (format YYYY-MM-DD).".to_string());
    }
    if !valid_optional_date(&draft.tanggal_selesai) {
        return Err("Tanggal selesai tidak valid (format YYYY-MM-DD).".to_string());
    }
    if let (Some(a), Some(b)) = (parse_ymd(&draft.tanggal_mulai), parse_ymd(&draft.tanggal_selesai)) {
        if b < a {
            return Err("Tanggal selesai tidak boleh lebih awal dari tanggal mulai.".to_string());
        }
    }
    if draft.status.trim().is_empty() || !EVENT_STATUSES.contains(&draft.status.trim()) {
        return Err("Status event tidak dikenal.".to_string());
    }
    Ok(())
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ExpenseDraft {
    pub kategori: String,
    pub tanggal: String,
    pub deskripsi: String,
    pub jumlah: f64,
    pub wallet: String,
}

pub fn validate_expense_draft(draft: &ExpenseDraft) -> Result<(), String> {
    if draft.kategori.trim().is_empty() {
        return Err("Kategori pengeluaran wajib dipilih.".to_string());
    }
    if parse_ymd(&draft.tanggal).is_none() {
        return Err("Tanggal pengeluaran tidak valid.".to_string());
    }
    if !draft.jumlah.is_finite() || draft.jumlah <= 0.0 {
        return Err("Jumlah pengeluaran wajib lebih dari 0.".to_string());
    }
    Ok(())
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChecklistView {
    pub template_id: String,
    pub item_id: String,
    pub nama: String,
    pub kategori: String,
    pub selesai: bool,
    pub updated_at: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ringkasan {
    pub dana_awal: f64,
    pub total_budget: f64,
    pub total_transport: f64,
    pub total_pengeluaran: f64,
    pub total_penjualan: f64,
    pub total_kas_adj: f64,
    pub saldo: f64,
    pub checklist_total: usize,
    pub checklist_selesai: usize,
}

fn value_number(v: Option<&Value>) -> f64 {
    match v {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0),
        Some(Value::String(s)) => s.trim().parse::<f64>().ok().unwrap_or(0.0),
        _ => 0.0,
    }
}

fn value_text(v: Option<&Value>) -> String {
    v.and_then(|x| x.as_str()).unwrap_or("").trim().to_string()
}

fn sum_rows_for_event(rows: &[Value], event_id: &str, field: &str) -> f64 {
    rows.iter()
        .filter(|row| value_text(row.get("eventId")) == event_id)
        .map(|row| value_number(row.get(field)))
        .filter(|v| v.is_finite())
        .sum()
}

fn remove_rows_for_event(rows: &mut Vec<Value>, event_id: &str) {
    rows.retain(|row| value_text(row.get("eventId")) != event_id);
}

impl SppdDb {
    /// Lengkapi template/checklist seperti `load()` web: template kosong diisi bawaan,
    /// setiap event punya satu item per template.
    pub fn ensure_defaults(&mut self) {
        if self.checklist_templates.is_empty() {
            self.checklist_templates = builtin_checklist_templates();
        }
        let templates: Vec<String> = self
            .checklist_templates
            .iter()
            .map(|t| t.id.clone())
            .collect();
        let events: Vec<(String, String)> = self
            .events
            .iter()
            .map(|e| (e.id.clone(), e.created_at.clone()))
            .collect();
        for (event_id, created_at) in events {
            for template_id in &templates {
                let exists = self
                    .checklist_items
                    .iter()
                    .any(|c| c.event_id == event_id && c.template_id == *template_id);
                if !exists {
                    self.checklist_items.push(ChecklistItem {
                        id: new_id("cki"),
                        user_id: "u1".to_string(),
                        event_id: event_id.clone(),
                        template_id: template_id.clone(),
                        status: "todo".to_string(),
                        updated_at: created_at.clone(),
                        extra: BTreeMap::new(),
                    });
                }
            }
        }
    }

    pub fn get_event(&self, id: &str) -> Option<&Event> {
        self.events.iter().find(|e| e.id == id)
    }

    pub fn get_sppd(&self, event_id: &str) -> Option<&Sppd> {
        self.sppd.iter().find(|s| s.event_id == event_id)
    }

    fn ensure_sppd(&mut self, event_id: &str) -> &mut Sppd {
        if let Some(pos) = self.sppd.iter().position(|s| s.event_id == event_id) {
            return &mut self.sppd[pos];
        }
        self.sppd.push(Sppd {
            id: new_id("sppd"),
            event_id: event_id.to_string(),
            status: "draft".to_string(),
            ..Sppd::default()
        });
        let last = self.sppd.len() - 1;
        &mut self.sppd[last]
    }

    pub fn save_event(
        &mut self,
        draft: &EventDraft,
        edit_id: Option<&str>,
        today_ymd: &str,
    ) -> Result<String, String> {
        validate_event_draft(draft)?;
        let status = draft.status.trim();
        if let Some(id) = edit_id {
            let Some(ev) = self.events.iter_mut().find(|e| e.id == id) else {
                return Err("Event yang diedit tidak ditemukan.".to_string());
            };
            ev.nama = draft.nama.trim().to_string();
            ev.lokasi = draft.lokasi.trim().to_string();
            ev.jenis = draft.jenis.trim().to_string();
            ev.peran_pic = draft.peran_pic.trim().to_string();
            ev.tanggal_mulai = draft.tanggal_mulai.trim().to_string();
            ev.tanggal_selesai = draft.tanggal_selesai.trim().to_string();
            ev.status = status.to_string();
            ev.catatan = draft.catatan.trim().to_string();
            ev.updated_at = today_ymd.to_string();
            return Ok(id.to_string());
        }
        let id = new_id("evt");
        self.events.push(Event {
            id: id.clone(),
            nama: draft.nama.trim().to_string(),
            jenis: draft.jenis.trim().to_string(),
            lokasi: draft.lokasi.trim().to_string(),
            tanggal_mulai: draft.tanggal_mulai.trim().to_string(),
            tanggal_selesai: draft.tanggal_selesai.trim().to_string(),
            status: status.to_string(),
            peran_pic: draft.peran_pic.trim().to_string(),
            catatan: draft.catatan.trim().to_string(),
            created_at: today_ymd.to_string(),
            updated_at: today_ymd.to_string(),
            user_id: "u1".to_string(),
            extra: BTreeMap::new(),
        });
        let templates: Vec<String> = self
            .checklist_templates
            .iter()
            .map(|t| t.id.clone())
            .collect();
        for template_id in templates {
            self.checklist_items.push(ChecklistItem {
                id: new_id("cki"),
                user_id: "u1".to_string(),
                event_id: id.clone(),
                template_id,
                status: "todo".to_string(),
                updated_at: today_ymd.to_string(),
                extra: BTreeMap::new(),
            });
        }
        Ok(id)
    }

    /// Hapus event beserta seluruh data turunannya seperti `deleteEvent` web.
    pub fn delete_event(&mut self, id: &str) -> bool {
        let before = self.events.len();
        self.events.retain(|e| e.id != id);
        if self.events.len() == before {
            return false;
        }
        self.sppd.retain(|s| s.event_id != id);
        self.expenses.retain(|e| e.event_id != id);
        self.checklist_items.retain(|c| c.event_id != id);
        for rows in [
            &mut self.transports,
            &mut self.event_products,
            &mut self.sales,
            &mut self.milestones,
            &mut self.kas_adj,
            &mut self.dana_cair,
            &mut self.prep_items,
        ] {
            remove_rows_for_event(rows, id);
        }
        true
    }

    pub fn save_sppd_meta(
        &mut self,
        event_id: &str,
        no_surat: &str,
        status: &str,
        dana_awal: f64,
    ) -> Result<(), String> {
        if !self.events.iter().any(|e| e.id == event_id) {
            return Err("Event tidak ditemukan.".to_string());
        }
        if !SPPD_STATUSES.contains(&status) {
            return Err("Status SPPD tidak dikenal.".to_string());
        }
        if !dana_awal.is_finite() || dana_awal < 0.0 {
            return Err("Dana awal tidak boleh negatif.".to_string());
        }
        let event_info = self
            .events
            .iter()
            .find(|e| e.id == event_id)
            .map(|e| (e.lokasi.clone(), e.nama.clone()));
        let sppd = self.ensure_sppd(event_id);
        sppd.no_surat = no_surat.trim().to_string();
        sppd.status = status.to_string();
        sppd.dana_awal = dana_awal;
        if let Some((lokasi, nama)) = event_info {
            if sppd.tujuan.is_empty() {
                sppd.tujuan = lokasi;
            }
            if sppd.kegiatan.is_empty() {
                sppd.kegiatan = nama;
            }
        }
        Ok(())
    }

    pub fn add_budget_item(
        &mut self,
        event_id: &str,
        kategori: &str,
        alokasi: f64,
        ket: &str,
        wallet: &str,
    ) -> Result<(), String> {
        if !self.events.iter().any(|e| e.id == event_id) {
            return Err("Event tidak ditemukan.".to_string());
        }
        let kategori = kategori.trim();
        if kategori.is_empty() {
            return Err("Komponen budget wajib dipilih.".to_string());
        }
        if !alokasi.is_finite() || alokasi <= 0.0 {
            return Err("Alokasi wajib lebih dari 0.".to_string());
        }
        let wallet = budget_wallet(kategori, wallet).to_string();
        let sppd = self.ensure_sppd(event_id);
        sppd.budget.push(BudgetItem {
            id: new_id("bdg"),
            kategori: kategori.to_string(),
            alokasi,
            ket: ket.trim().to_string(),
            wallet,
            extra: BTreeMap::new(),
        });
        Ok(())
    }

    pub fn delete_budget_item(&mut self, event_id: &str, item_id: &str) -> bool {
        let Some(sppd) = self.sppd.iter_mut().find(|s| s.event_id == event_id) else {
            return false;
        };
        let before = sppd.budget.len();
        sppd.budget.retain(|b| b.id != item_id);
        sppd.budget.len() != before
    }

    pub fn add_expense(
        &mut self,
        event_id: &str,
        draft: &ExpenseDraft,
        edit_id: Option<&str>,
    ) -> Result<(), String> {
        if !self.events.iter().any(|e| e.id == event_id) {
            return Err("Event tidak ditemukan.".to_string());
        }
        validate_expense_draft(draft)?;
        let wallet = wallet_key(&draft.wallet).to_string();
        if let Some(id) = edit_id {
            let Some(exp) = self.expenses.iter_mut().find(|e| e.id == id && e.event_id == event_id) else {
                return Err("Pengeluaran yang diedit tidak ditemukan.".to_string());
            };
            exp.kategori = draft.kategori.trim().to_string();
            exp.tanggal = draft.tanggal.trim().to_string();
            exp.deskripsi = draft.deskripsi.trim().to_string();
            exp.jumlah = draft.jumlah;
            exp.wallet = wallet;
            return Ok(());
        }
        self.expenses.push(Expense {
            id: new_id("exp"),
            event_id: event_id.to_string(),
            kategori: draft.kategori.trim().to_string(),
            tanggal: draft.tanggal.trim().to_string(),
            deskripsi: draft.deskripsi.trim().to_string(),
            jumlah: draft.jumlah,
            wallet,
            bukti_drive_id: String::new(),
            bukti_link: String::new(),
            extra: BTreeMap::new(),
        });
        Ok(())
    }

    pub fn delete_expense(&mut self, id: &str) -> bool {
        let before = self.expenses.len();
        self.expenses.retain(|e| e.id != id);
        self.expenses.len() != before
    }

    /// Item checklist untuk event, terurut sesuai urutan template (join template + status item).
    pub fn checklist_view(&self, event_id: &str) -> Vec<ChecklistView> {
        let mut out = Vec::new();
        let mut templates: Vec<&ChecklistTemplate> = self.checklist_templates.iter().collect();
        templates.sort_by_key(|t| t.urutan);
        for tpl in templates {
            if let Some(item) = self
                .checklist_items
                .iter()
                .find(|c| c.event_id == event_id && c.template_id == tpl.id)
            {
                out.push(ChecklistView {
                    template_id: tpl.id.clone(),
                    item_id: item.id.clone(),
                    nama: tpl.nama.clone(),
                    kategori: tpl.kategori.clone(),
                    selesai: item.status == "selesai",
                    updated_at: item.updated_at.clone(),
                });
            }
        }
        out
    }

    pub fn toggle_checklist_item(&mut self, item_id: &str, today_ymd: &str) -> Result<bool, String> {
        let Some(item) = self.checklist_items.iter_mut().find(|c| c.id == item_id) else {
            return Err("Item checklist tidak ditemukan.".to_string());
        };
        let done = item.status != "selesai";
        item.status = if done { "selesai" } else { "todo" }.to_string();
        item.updated_at = today_ymd.to_string();
        Ok(done)
    }

    /// Tambah item checklist: template baru (berlaku semua event) + item untuk setiap event.
    pub fn add_checklist_template(
        &mut self,
        nama: &str,
        today_ymd: &str,
    ) -> Result<String, String> {
        let nama = nama.trim();
        if nama.is_empty() {
            return Err("Nama item checklist wajib diisi.".to_string());
        }
        let next_urutan = self
            .checklist_templates
            .iter()
            .map(|t| t.urutan)
            .max()
            .unwrap_or(0)
            + 1;
        let id = new_id("ckt");
        self.checklist_templates.push(ChecklistTemplate {
            id: id.clone(),
            user_id: "u1".to_string(),
            kategori: "Kustom".to_string(),
            nama: nama.to_string(),
            urutan: next_urutan,
            extra: BTreeMap::new(),
        });
        let event_ids: Vec<String> = self.events.iter().map(|e| e.id.clone()).collect();
        for event_id in event_ids {
            self.checklist_items.push(ChecklistItem {
                id: new_id("cki"),
                user_id: "u1".to_string(),
                event_id,
                template_id: id.clone(),
                status: "todo".to_string(),
                updated_at: today_ymd.to_string(),
                extra: BTreeMap::new(),
            });
        }
        Ok(id)
    }

    pub fn rename_checklist_template(&mut self, template_id: &str, nama: &str) -> Result<(), String> {
        let nama = nama.trim();
        if nama.is_empty() {
            return Err("Nama item checklist wajib diisi.".to_string());
        }
        let Some(tpl) = self.checklist_templates.iter_mut().find(|t| t.id == template_id) else {
            return Err("Item checklist tidak ditemukan.".to_string());
        };
        tpl.nama = nama.to_string();
        Ok(())
    }

    pub fn delete_checklist_template(&mut self, template_id: &str) -> bool {
        let before = self.checklist_templates.len();
        self.checklist_templates.retain(|t| t.id != template_id);
        self.checklist_items.retain(|c| c.template_id != template_id);
        self.checklist_templates.len() != before
    }

    pub fn ringkasan_event(&self, event_id: &str) -> Ringkasan {
        let sppd = self.get_sppd(event_id);
        let dana_awal = sppd.map(|s| s.dana_awal).unwrap_or(0.0);
        let total_budget: f64 = sppd
            .map(|s| s.budget.iter().map(|b| b.alokasi).filter(|v| v.is_finite()).sum())
            .unwrap_or(0.0);
        let total_expense: f64 = self
            .expenses
            .iter()
            .filter(|e| e.event_id == event_id)
            .map(|e| e.jumlah)
            .filter(|v| v.is_finite())
            .sum();
        let total_transport = sum_rows_for_event(&self.transports, event_id, "totalBiaya");
        let total_sales = sum_rows_for_event(&self.sales, event_id, "total");
        let total_kas_adj = sum_rows_for_event(&self.kas_adj, event_id, "jumlah");
        let pengeluaran = total_transport + total_expense;
        let saldo = dana_awal + total_sales + total_kas_adj - pengeluaran;
        let view = self.checklist_view(event_id);
        Ringkasan {
            dana_awal,
            total_budget,
            total_transport,
            total_pengeluaran: total_expense,
            total_penjualan: total_sales,
            total_kas_adj,
            saldo,
            checklist_total: view.len(),
            checklist_selesai: view.iter().filter(|c| c.selesai).count(),
        }
    }
}

// ---------------------------------------------------------------------------
// Penyimpanan lokal & ekspor HTML
// ---------------------------------------------------------------------------

pub fn storage_path() -> std::path::PathBuf {
    app_data_dir().join(SPPD_FILE)
}

pub fn load_db_from(dir: &Path) -> Result<SppdDb, String> {
    match read_file_in(dir, SPPD_FILE) {
        None => Ok(SppdDb::default()),
        Some(text) => {
            if text.trim().is_empty() {
                return Ok(SppdDb::default());
            }
            serde_json::from_str::<SppdDb>(&text).map_err(|e| {
                format!(
                    "File data SPPD ({}) tidak dapat dibaca: {e}. Perbaiki atau pindahkan file tersebut lalu muat ulang.",
                    dir.join(SPPD_FILE).display()
                )
            })
        }
    }
}

pub fn save_db_to(dir: &Path, db: &SppdDb) -> Result<(), String> {
    let text = serde_json::to_string_pretty(db)
        .map_err(|e| format!("Gagal menyusun data SPPD: {e}"))?;
    write_file_in(dir, SPPD_FILE, &text).map(|_| ())
}

pub fn load_state_from(dir: &Path) -> Result<SppdDb, String> {
    let mut db = load_db_from(dir)?;
    db.ensure_defaults();
    Ok(db)
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TransportView {
    pub tanggal: String,
    pub leg: String,
    pub mode: String,
    pub rute: String,
    pub wallet: String,
    pub total_biaya: f64,
}

pub fn transport_views(db: &SppdDb, event_id: &str) -> Vec<TransportView> {
    db.transports
        .iter()
        .filter(|row| value_text(row.get("eventId")) == event_id)
        .map(|row| {
            let asal = value_text(row.get("ruteAsal"));
            let tujuan = value_text(row.get("ruteTujuan"));
            let rute = if asal.is_empty() && tujuan.is_empty() {
                "-".to_string()
            } else {
                format!("{asal} → {tujuan}")
            };
            TransportView {
                tanggal: value_text(row.get("tanggal")),
                leg: value_text(row.get("leg")),
                mode: value_text(row.get("mode")),
                rute,
                wallet: wallet_key(&value_text(row.get("wallet"))).to_string(),
                total_biaya: value_number(row.get("totalBiaya")),
            }
        })
        .collect()
}

pub fn build_ringkasan_html(db: &SppdDb, event: &Event) -> String {
    let r = db.ringkasan_event(&event.id);
    let sppd = db.get_sppd(&event.id).cloned().unwrap_or_default();
    let budgets = sppd.budget.clone();
    let expenses: Vec<&Expense> = db
        .expenses
        .iter()
        .filter(|e| e.event_id == event.id)
        .collect();
    let transports = transport_views(db, &event.id);
    let checklist = db.checklist_view(&event.id);
    let esc = escape_html;
    let e = |s: &str| esc(s);

    let mut html = String::new();
    html.push_str("<!DOCTYPE html><html lang=\"id\"><head><meta charset=\"utf-8\"><title>Ringkasan SPPD - ");
    html.push_str(&e(&event.nama));
    html.push_str("</title><style>");
    html.push_str(
        "body{font-family:Inter,system-ui,Arial,sans-serif;color:#090b0c;margin:24px;font-size:12px;line-height:1.5}\
         h1{font-size:18px;margin:0 0 4px}h2{font-size:13px;margin:18px 0 6px;border-bottom:1px solid #d9dee0;padding-bottom:4px;text-transform:uppercase;letter-spacing:.04em}\
         table{width:100%;border-collapse:collapse;margin:4px 0 8px}th,td{border:1px solid #d9dee0;padding:5px 6px;text-align:left;vertical-align:top}\
         th{background:#f4f6f7;font-weight:600}td.num,th.num{text-align:right;white-space:nowrap}\
         .meta{color:#4b5b60;margin:0 0 12px}.sum{display:flex;flex-wrap:wrap;gap:8px;margin:8px 0}\
         .sum div{border:1px solid #d9dee0;border-radius:8px;padding:8px 10px;min-width:130px}.sum span{display:block;color:#4b5b60;font-size:10px;text-transform:uppercase}\
         .sum strong{font-size:13px}.ck{list-style:none;padding:0;margin:0}.ck li{padding:3px 0;border-bottom:1px solid #eef1f2}@media print{body{margin:12mm}}",
    );
    html.push_str("</style></head><body>");
    html.push_str("<h1>Ringkasan SPPD Toolbox</h1>");
    html.push_str(&format!(
        "<p class=\"meta\">{} · {} · {} → {} · Status: {}</p>",
        e(&event.nama),
        e(if event.lokasi.is_empty() { "-" } else { &event.lokasi }),
        e(if event.tanggal_mulai.is_empty() { "-" } else { &event.tanggal_mulai }),
        e(if event.tanggal_selesai.is_empty() { "-" } else { &event.tanggal_selesai }),
        e(event_status_label(&event.status))
    ));

    // Identitas event & SPPD
    html.push_str("<h2>Identitas Event &amp; SPPD</h2><table><tbody>");
    let rows = [
        ("Nama Event / Tugas", event.nama.clone()),
        ("Jenis Tugas", event.jenis.clone()),
        ("Kota / Lokasi", event.lokasi.clone()),
        (
            "Tanggal Perjalanan",
            format!(
                "{} s.d. {}",
                format_ymd_or_raw(&event.tanggal_mulai),
                format_ymd_or_raw(&event.tanggal_selesai)
            ),
        ),
        ("Peran PIC", event.peran_pic.clone()),
        ("Status Event", event_status_label(&event.status).to_string()),
        ("No. Surat SPPD", sppd.no_surat.clone()),
        ("Status SPPD", sppd_status_label(&sppd.status).to_string()),
        ("Catatan", event.catatan.clone()),
    ];
    for (label, value) in rows {
        html.push_str(&format!(
            "<tr><th style=\"width:190px\">{}</th><td>{}</td></tr>",
            e(label),
            e(if value.trim().is_empty() { "-" } else { value.trim() })
        ));
    }
    html.push_str("</tbody></table>");

    // Ringkasan uang
    html.push_str("<h2>Ringkasan Keuangan</h2><div class=\"sum\">");
    let cards = [
        ("Dana Awal", r.dana_awal),
        ("Total Alokasi Budget", r.total_budget),
        ("Penjualan", r.total_penjualan),
        ("Penyesuaian Kas", r.total_kas_adj),
        ("Transport", r.total_transport),
        ("Pengeluaran", r.total_pengeluaran),
        ("Saldo", r.saldo),
    ];
    for (label, value) in cards {
        html.push_str(&format!(
            "<div><span>{}</span><strong>{}</strong></div>",
            e(label),
            e(&format_uang(value))
        ));
    }
    html.push_str("</div>");
    html.push_str(&format!(
        "<p>Saldo = dana awal + penjualan + penyesuaian kas − transport − pengeluaran = <strong>{}</strong>. Checklist: {}/{} selesai.</p>",
        e(&format_uang(r.saldo)),
        r.checklist_selesai,
        r.checklist_total
    ));

    // Budget
    html.push_str("<h2>Rincian Alokasi Budget</h2>");
    if budgets.is_empty() {
        html.push_str("<p>Belum ada alokasi budget.</p>");
    } else {
        html.push_str("<table><thead><tr><th>Komponen</th><th>Wallet</th><th>Keterangan</th><th class=\"num\">Alokasi</th></tr></thead><tbody>");
        for b in &budgets {
            html.push_str(&format!(
                "<tr><td>{}</td><td>{}</td><td>{}</td><td class=\"num\">{}</td></tr>",
                e(&b.kategori),
                e(budget_wallet(&b.kategori, &b.wallet)),
                e(if b.ket.trim().is_empty() { "-" } else { b.ket.trim() }),
                e(&format_uang(b.alokasi))
            ));
        }
        html.push_str(&format!(
            "<tr><th colspan=\"3\">Total Alokasi</th><th class=\"num\">{}</th></tr>",
            e(&format_uang(r.total_budget))
        ));
        html.push_str("</tbody></table>");
    }

    // Transport
    html.push_str("<h2>Transportasi</h2>");
    if transports.is_empty() {
        html.push_str("<p>Belum ada data transport.</p>");
    } else {
        html.push_str("<table><thead><tr><th>Tanggal</th><th>Leg</th><th>Rute</th><th>Mode</th><th>Wallet</th><th class=\"num\">Biaya</th></tr></thead><tbody>");
        for t in &transports {
            html.push_str(&format!(
                "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td class=\"num\">{}</td></tr>",
                e(&fallback_dash(&t.tanggal)),
                e(&fallback_dash(&t.leg)),
                e(&t.rute),
                e(&fallback_dash(&t.mode)),
                e(&t.wallet),
                e(&format_uang(t.total_biaya))
            ));
        }
        html.push_str(&format!(
            "<tr><th colspan=\"5\">Total Transport</th><th class=\"num\">{}</th></tr>",
            e(&format_uang(r.total_transport))
        ));
        html.push_str("</tbody></table>");
    }

    // Pengeluaran
    html.push_str("<h2>Pengeluaran</h2>");
    if expenses.is_empty() {
        html.push_str("<p>Belum ada pengeluaran manual.</p>");
    } else {
        html.push_str("<table><thead><tr><th>Tanggal</th><th>Kategori</th><th>Deskripsi</th><th>Wallet</th><th class=\"num\">Jumlah</th></tr></thead><tbody>");
        for x in &expenses {
            html.push_str(&format!(
                "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td class=\"num\">{}</td></tr>",
                e(&fallback_dash(&x.tanggal)),
                e(&fallback_dash(&x.kategori)),
                e(&fallback_dash(&x.deskripsi)),
                e(wallet_key(&x.wallet)),
                e(&format_uang(x.jumlah))
            ));
        }
        html.push_str(&format!(
            "<tr><th colspan=\"4\">Total Pengeluaran</th><th class=\"num\">{}</th></tr>",
            e(&format_uang(r.total_pengeluaran))
        ));
        html.push_str("</tbody></table>");
    }

    // Checklist
    html.push_str("<h2>Checklist Persiapan</h2>");
    html.push_str(&format!(
        "<p>{} dari {} item selesai.</p>",
        r.checklist_selesai, r.checklist_total
    ));
    if checklist.is_empty() {
        html.push_str("<p>Belum ada item checklist.</p>");
    } else {
        html.push_str("<ul class=\"ck\">");
        for c in &checklist {
            html.push_str(&format!(
                "<li>[{}] {} <span style=\"color:#4b5b60\">({})</span></li>",
                if c.selesai { "x" } else { " " },
                e(&c.nama),
                e(&c.kategori)
            ));
        }
        html.push_str("</ul>");
    }
    html.push_str(&format!(
        "<p class=\"meta\" style=\"margin-top:16px\">Dibuat dari ReynaHub Desktop (SPPD Toolbox) · {} WIB</p>",
        e(&today_wib())
    ));
    html.push_str("</body></html>");
    html
}

fn format_ymd_or_raw(raw: &str) -> String {
    let long = format_ymd_long(raw);
    if long.is_empty() {
        if raw.trim().is_empty() {
            "-".to_string()
        } else {
            raw.trim().to_string()
        }
    } else {
        long
    }
}

fn fallback_dash(s: &str) -> String {
    if s.trim().is_empty() {
        "-".to_string()
    } else {
        s.trim().to_string()
    }
}

// ---------------------------------------------------------------------------
// UI
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
enum ConfirmAction {
    Event(String),
    Expense(String),
    Budget(String, String),
    Checklist(String),
}

#[derive(Clone, Copy)]
struct SppdSignals {
    db: Signal<Result<SppdDb, String>>,
    selected: Signal<Option<String>>,
    notice: Signal<Option<(bool, String)>>,
    ev_open: Signal<bool>,
    ev_edit_id: Signal<Option<String>>,
    ev_nama: Signal<String>,
    ev_lokasi: Signal<String>,
    ev_jenis: Signal<String>,
    ev_peran: Signal<String>,
    ev_mulai: Signal<String>,
    ev_selesai: Signal<String>,
    ev_status: Signal<String>,
    ev_catatan: Signal<String>,
    ev_error: Signal<Option<String>>,
    confirm: Signal<Option<ConfirmAction>>,
    sp_no: Signal<String>,
    sp_status: Signal<String>,
    sp_dana: Signal<String>,
    sp_error: Signal<Option<String>>,
    b_kategori: Signal<String>,
    b_alokasi: Signal<String>,
    b_ket: Signal<String>,
    b_wallet: Signal<String>,
    b_error: Signal<Option<String>>,
    x_edit_id: Signal<Option<String>>,
    x_kategori: Signal<String>,
    x_tanggal: Signal<String>,
    x_deskripsi: Signal<String>,
    x_jumlah: Signal<String>,
    x_wallet: Signal<String>,
    x_error: Signal<Option<String>>,
    ck_nama: Signal<String>,
    ck_error: Signal<Option<String>>,
    ck_edit_id: Signal<Option<String>>,
    ck_edit_nama: Signal<String>,
    ck_edit_error: Signal<Option<String>>,
}

fn with_db<R>(mut s: SppdSignals, f: impl FnOnce(&mut SppdDb) -> R) -> Option<R> {
    let mut guard = s.db.write();
    match guard.as_mut() {
        Ok(db) => Some(f(db)),
        Err(_) => None,
    }
}

fn persist(mut s: SppdSignals) -> bool {
    let snapshot = (s.db)();
    match snapshot {
        Ok(db) => match save_db_to(&app_data_dir(), &db) {
            Ok(()) => true,
            Err(err) => {
                s.notice.set(Some((false, err)));
                false
            }
        },
        Err(_) => false,
    }
}

fn open_new_event(mut s: SppdSignals) {
    s.ev_edit_id.set(None);
    s.ev_nama.set(String::new());
    s.ev_lokasi.set(String::new());
    s.ev_jenis.set("Booth Event Balapan".to_string());
    s.ev_peran.set("PIC Booth".to_string());
    s.ev_mulai.set(String::new());
    s.ev_selesai.set(String::new());
    s.ev_status.set("draft".to_string());
    s.ev_catatan.set(String::new());
    s.ev_error.set(None);
    s.ev_open.set(true);
}

fn open_edit_event(mut s: SppdSignals, ev: &Event) {
    s.ev_edit_id.set(Some(ev.id.clone()));
    s.ev_nama.set(ev.nama.clone());
    s.ev_lokasi.set(ev.lokasi.clone());
    s.ev_jenis.set(ev.jenis.clone());
    s.ev_peran.set(ev.peran_pic.clone());
    s.ev_mulai.set(ev.tanggal_mulai.clone());
    s.ev_selesai.set(ev.tanggal_selesai.clone());
    s.ev_status.set(if EVENT_STATUSES.contains(&ev.status.as_str()) {
        ev.status.clone()
    } else {
        "draft".to_string()
    });
    s.ev_catatan.set(ev.catatan.clone());
    s.ev_error.set(None);
    s.ev_open.set(true);
}

fn submit_event_form(mut s: SppdSignals) {
    let draft = EventDraft {
        nama: (s.ev_nama)(),
        lokasi: (s.ev_lokasi)(),
        jenis: (s.ev_jenis)(),
        peran_pic: (s.ev_peran)(),
        tanggal_mulai: (s.ev_mulai)(),
        tanggal_selesai: (s.ev_selesai)(),
        status: (s.ev_status)(),
        catatan: (s.ev_catatan)(),
    };
    let edit_id = (s.ev_edit_id)();
    let today = today_wib();
    let result = with_db(s, |db| db.save_event(&draft, edit_id.as_deref(), &today));
    match result {
        Some(Ok(_)) => {
            if persist(s) {
                s.ev_open.set(false);
                s.notice.set(Some((true, "Event tersimpan.".to_string())));
            }
        }
        Some(Err(err)) => s.ev_error.set(Some(err)),
        None => s.ev_error.set(Some("Data belum dimuat.".to_string())),
    }
}

fn open_detail(mut s: SppdSignals, id: &str) {
    let meta = {
        let snapshot = (s.db)();
        match snapshot {
            Ok(db) => db.get_sppd(id).cloned(),
            Err(_) => None,
        }
    };
    match meta {
        Some(sp) => {
            s.sp_no.set(sp.no_surat);
            s.sp_status.set(if SPPD_STATUSES.contains(&sp.status.as_str()) {
                sp.status
            } else {
                "draft".to_string()
            });
            s.sp_dana.set(format_uang_input(sp.dana_awal));
        }
        None => {
            s.sp_no.set(String::new());
            s.sp_status.set("draft".to_string());
            s.sp_dana.set(String::new());
        }
    }
    s.selected.set(Some(id.to_string()));
    s.notice.set(None);
    s.confirm.set(None);
    s.sp_error.set(None);
    s.b_kategori.set(BUDGET_POS[0].to_string());
    s.b_alokasi.set(String::new());
    s.b_ket.set(String::new());
    s.b_wallet.set("Kas".to_string());
    s.b_error.set(None);
    s.x_edit_id.set(None);
    s.x_kategori.set(EXPENSE_CATEGORIES[0].to_string());
    s.x_tanggal.set(today_wib());
    s.x_deskripsi.set(String::new());
    s.x_jumlah.set(String::new());
    s.x_wallet.set("Kas".to_string());
    s.x_error.set(None);
    s.ck_nama.set(String::new());
    s.ck_error.set(None);
    s.ck_edit_id.set(None);
    s.ck_edit_nama.set(String::new());
    s.ck_edit_error.set(None);
}

fn save_sppd_meta(mut s: SppdSignals, event_id: &str) {
    let status = (s.sp_status)();
    let dana = parse_rupiah(&(s.sp_dana)());
    let no = (s.sp_no)();
    let result = with_db(s, |db| db.save_sppd_meta(event_id, &no, &status, dana));
    match result {
        Some(Ok(())) => {
            if persist(s) {
                s.sp_error.set(None);
                s.notice.set(Some((true, "Data SPPD tersimpan.".to_string())));
            }
        }
        Some(Err(err)) => s.sp_error.set(Some(err)),
        None => s.sp_error.set(Some("Data belum dimuat.".to_string())),
    }
}

fn add_budget(mut s: SppdSignals, event_id: &str) {
    let kategori = (s.b_kategori)();
    let alokasi = parse_rupiah(&(s.b_alokasi)());
    let ket = (s.b_ket)();
    let wallet = (s.b_wallet)();
    let result = with_db(s, |db| db.add_budget_item(event_id, &kategori, alokasi, &ket, &wallet));
    match result {
        Some(Ok(())) => {
            if persist(s) {
                s.b_alokasi.set(String::new());
                s.b_ket.set(String::new());
                s.b_error.set(None);
                s.notice.set(Some((true, "Alokasi budget ditambahkan.".to_string())));
            }
        }
        Some(Err(err)) => s.b_error.set(Some(err)),
        None => s.b_error.set(Some("Data belum dimuat.".to_string())),
    }
}

fn submit_expense(mut s: SppdSignals, event_id: &str) {
    let draft = ExpenseDraft {
        kategori: (s.x_kategori)(),
        tanggal: (s.x_tanggal)(),
        deskripsi: (s.x_deskripsi)(),
        jumlah: parse_rupiah(&(s.x_jumlah)()),
        wallet: (s.x_wallet)(),
    };
    let edit_id = (s.x_edit_id)();
    let result = with_db(s, |db| db.add_expense(event_id, &draft, edit_id.as_deref()));
    match result {
        Some(Ok(())) => {
            if persist(s) {
                let edited = edit_id.is_some();
                s.x_edit_id.set(None);
                s.x_deskripsi.set(String::new());
                s.x_jumlah.set(String::new());
                s.x_error.set(None);
                s.notice.set(Some((
                    true,
                    if edited {
                        "Pengeluaran diperbarui.".to_string()
                    } else {
                        "Pengeluaran dicatat.".to_string()
                    },
                )));
            }
        }
        Some(Err(err)) => s.x_error.set(Some(err)),
        None => s.x_error.set(Some("Data belum dimuat.".to_string())),
    }
}

fn start_edit_expense(mut s: SppdSignals, exp: &Expense) {
    s.x_edit_id.set(Some(exp.id.clone()));
    s.x_kategori.set(if EXPENSE_CATEGORIES.contains(&exp.kategori.as_str()) {
        exp.kategori.clone()
    } else {
        EXPENSE_CATEGORIES[0].to_string()
    });
    s.x_tanggal.set(exp.tanggal.clone());
    s.x_deskripsi.set(exp.deskripsi.clone());
    s.x_jumlah.set(format_uang_input(exp.jumlah));
    s.x_wallet.set(wallet_key(&exp.wallet).to_string());
    s.x_error.set(None);
}

fn cancel_edit_expense(mut s: SppdSignals) {
    s.x_edit_id.set(None);
    s.x_deskripsi.set(String::new());
    s.x_jumlah.set(String::new());
    s.x_error.set(None);
}

fn toggle_checklist(mut s: SppdSignals, item_id: &str) {
    let today = today_wib();
    let result = with_db(s, |db| db.toggle_checklist_item(item_id, &today));
    match result {
        Some(Ok(_)) => {
            persist(s);
        }
        Some(Err(err)) => s.notice.set(Some((false, err))),
        None => s.notice.set(Some((false, "Data belum dimuat.".to_string()))),
    }
}

fn add_checklist(mut s: SppdSignals) {
    let nama = (s.ck_nama)();
    let today = today_wib();
    let result = with_db(s, |db| db.add_checklist_template(&nama, &today));
    match result {
        Some(Ok(_)) => {
            if persist(s) {
                s.ck_nama.set(String::new());
                s.ck_error.set(None);
                s.notice.set(Some((
                    true,
                    "Item checklist ditambahkan ke template bersama (berlaku untuk semua event)."
                        .to_string(),
                )));
            }
        }
        Some(Err(err)) => s.ck_error.set(Some(err)),
        None => s.ck_error.set(Some("Data belum dimuat.".to_string())),
    }
}

fn start_edit_checklist(mut s: SppdSignals, template_id: &str, nama: &str) {
    s.ck_edit_id.set(Some(template_id.to_string()));
    s.ck_edit_nama.set(nama.to_string());
    s.ck_edit_error.set(None);
}

fn save_edit_checklist(mut s: SppdSignals) {
    let Some(template_id) = (s.ck_edit_id)() else {
        return;
    };
    let nama = (s.ck_edit_nama)();
    let result = with_db(s, |db| db.rename_checklist_template(&template_id, &nama));
    match result {
        Some(Ok(())) => {
            if persist(s) {
                s.ck_edit_id.set(None);
                s.ck_edit_nama.set(String::new());
                s.ck_edit_error.set(None);
            }
        }
        Some(Err(err)) => s.ck_edit_error.set(Some(err)),
        None => s.ck_edit_error.set(Some("Data belum dimuat.".to_string())),
    }
}

fn run_confirm(mut s: SppdSignals) {
    let Some(action) = (s.confirm)() else {
        return;
    };
    let done = with_db(s, |db| match &action {
        ConfirmAction::Event(id) => {
            db.delete_event(id);
        }
        ConfirmAction::Expense(id) => {
            db.delete_expense(id);
        }
        ConfirmAction::Budget(event_id, item_id) => {
            db.delete_budget_item(event_id, item_id);
        }
        ConfirmAction::Checklist(template_id) => {
            db.delete_checklist_template(template_id);
        }
    });
    if done.is_none() {
        s.notice.set(Some((false, "Data belum dimuat.".to_string())));
        return;
    }
    if persist(s) {
        s.confirm.set(None);
        match &action {
            ConfirmAction::Event(id) => {
                if (s.selected)() == Some(id.clone()) {
                    s.selected.set(None);
                }
            }
            ConfirmAction::Expense(_) => {}
            ConfirmAction::Budget(_, _) => {}
            ConfirmAction::Checklist(template_id) => {
                if (s.ck_edit_id)() == Some(template_id.clone()) {
                    s.ck_edit_id.set(None);
                }
            }
        }
        s.notice.set(Some((true, "Data dihapus.".to_string())));
    }
}

fn export_ringkasan(mut s: SppdSignals, event_id: &str) {
    let snapshot = (s.db)();
    let Ok(db) = snapshot else {
        s.notice.set(Some((false, "Data belum dimuat.".to_string())));
        return;
    };
    let Some(ev) = db.get_event(event_id) else {
        s.notice.set(Some((false, "Event tidak ditemukan.".to_string())));
        return;
    };
    let html = build_ringkasan_html(&db, ev);
    let name = format!("Ringkasan-SPPD-{}", ev.nama.trim());
    match print_html(&name, &html) {
        Ok(path) => s.notice.set(Some((
            true,
            format!(
                "Ringkasan HTML diekspor ke {} dan dibuka di browser. Gunakan Cetak / Simpan PDF atau Ctrl+P.",
                path.display()
            ),
        ))),
        Err(err) => s.notice.set(Some((false, err))),
    }
}

#[component]
pub fn SppdToolbox() -> Element {
    let mut s = SppdSignals {
        db: use_signal(|| load_state_from(&app_data_dir())),
        selected: use_signal(|| None::<String>),
        notice: use_signal(|| None::<(bool, String)>),
        ev_open: use_signal(|| false),
        ev_edit_id: use_signal(|| None::<String>),
        ev_nama: use_signal(String::new),
        ev_lokasi: use_signal(String::new),
        ev_jenis: use_signal(String::new),
        ev_peran: use_signal(String::new),
        ev_mulai: use_signal(String::new),
        ev_selesai: use_signal(String::new),
        ev_status: use_signal(|| "draft".to_string()),
        ev_catatan: use_signal(String::new),
        ev_error: use_signal(|| None::<String>),
        confirm: use_signal(|| None::<ConfirmAction>),
        sp_no: use_signal(String::new),
        sp_status: use_signal(|| "draft".to_string()),
        sp_dana: use_signal(String::new),
        sp_error: use_signal(|| None::<String>),
        b_kategori: use_signal(|| BUDGET_POS[0].to_string()),
        b_alokasi: use_signal(String::new),
        b_ket: use_signal(String::new),
        b_wallet: use_signal(|| "Kas".to_string()),
        b_error: use_signal(|| None::<String>),
        x_edit_id: use_signal(|| None::<String>),
        x_kategori: use_signal(|| EXPENSE_CATEGORIES[0].to_string()),
        x_tanggal: use_signal(|| today_wib()),
        x_deskripsi: use_signal(String::new),
        x_jumlah: use_signal(String::new),
        x_wallet: use_signal(|| "Kas".to_string()),
        x_error: use_signal(|| None::<String>),
        ck_nama: use_signal(String::new),
        ck_error: use_signal(|| None::<String>),
        ck_edit_id: use_signal(|| None::<String>),
        ck_edit_nama: use_signal(String::new),
        ck_edit_error: use_signal(|| None::<String>),
    };

    let db_state = (s.db)();
    let notice_now = (s.notice)();
    let selected_now = (s.selected)();
    let confirm_now = (s.confirm)();
    let ev_open_now = (s.ev_open)();

    let detail = match (&db_state, &selected_now) {
        (Ok(db), Some(id)) => db.get_event(id).map(|ev| {
            let event = ev.clone();
            let ringkasan = db.ringkasan_event(id);
            let sppd = db.get_sppd(id).cloned().unwrap_or_default();
            let checklist = db.checklist_view(id);
            let mut expenses: Vec<Expense> = db
                .expenses
                .iter()
                .filter(|e| e.event_id == *id)
                .cloned()
                .collect();
            expenses.sort_by(|a, b| b.tanggal.cmp(&a.tanggal));
            let transports = transport_views(db, id);
            (event, ringkasan, sppd, checklist, expenses, transports)
        }),
        _ => None,
    };

    let content: Element = match &db_state {
        Err(message) => rsx! {
            div { class: "state-panel error", role: "alert",
                p { class: "state-title", "Data SPPD lokal tidak dapat dibaca" }
                p { "{message}" }
                p { class: "m-note", "Data lama tidak ditimpa. Perbaiki file lalu muat ulang." }
                button { class: "btn btn-primary", r#type: "button",
                    onclick: move |_| s.db.set(load_state_from(&app_data_dir())),
                    "Muat ulang" }
            }
        },
        Ok(db) => {
            if let Some((event, ringkasan, sppd, checklist, expenses, transports)) = detail {
                let event_id = event.id.clone();
                let event_id_meta = event_id.clone();
                let event_id_budget = event_id.clone();
                let event_id_expense = event_id.clone();
                let ev_edit = event.clone();
                let ev_del = event.id.clone();
                let ev_export = event.id.clone();
                let mut budgets = sppd.budget.clone();
                budgets.sort_by(|a, b| a.kategori.cmp(&b.kategori).then(a.id.cmp(&b.id)));
                let sp_error_now = (s.sp_error)();
                let b_error_now = (s.b_error)();
                let x_error_now = (s.x_error)();
                let ck_error_now = (s.ck_error)();
                let ck_edit_id_now = (s.ck_edit_id)();
                let ck_edit_error_now = (s.ck_edit_error)();
                let x_edit_id_now = (s.x_edit_id)();
                let b_kategori_now = (s.b_kategori)();
                let b_wallet_now = (s.b_wallet)();
                let x_kategori_now = (s.x_kategori)();
                let x_wallet_now = (s.x_wallet)();
                let sp_status_now = (s.sp_status)();
                let tanggal_long = format_ymd_or_raw(&event.tanggal_mulai);
                let selesai_long = format_ymd_or_raw(&event.tanggal_selesai);
                let jenis_text = if event.jenis.is_empty() {
                    "Event Tugas".to_string()
                } else {
                    event.jenis.clone()
                };
                let lokasi_text = if event.lokasi.is_empty() {
                    "-".to_string()
                } else {
                    event.lokasi.clone()
                };
                let peran_text = if event.peran_pic.is_empty() {
                    "-".to_string()
                } else {
                    event.peran_pic.clone()
                };
                rsx! {
                    div { class: "sppd-detail",
                        div { class: "doc-actions sppd-detail-top",
                            button { class: "btn btn-secondary btn-sm", r#type: "button", onclick: move |_| s.selected.set(None), "Kembali ke Daftar Event" }
                        }

                        div { class: "card doc-card",
                            div { class: "sppd-event-head",
                                div {
                                    div { class: "doc-card-title", "{jenis_text}" }
                                    h2 { class: "sppd-event-title", "{event.nama}" }
                                    p { class: "m-note",
                                        "{lokasi_text} · {tanggal_long} → {selesai_long}"
                                    }
                                    p { class: "m-note",
                                        "PIC: {peran_text} · Status: {event_status_label(&event.status)}"
                                    }
                                    if !event.catatan.is_empty() {
                                        p { class: "m-note", "Catatan: {event.catatan}" }
                                    }
                                }
                                div { class: "doc-actions",
                                    span { class: "badge badge-info", "{event_status_label(&event.status)}" }
                                    button { class: "btn btn-secondary btn-sm", r#type: "button", onclick: move |_| open_edit_event(s, &ev_edit), "Edit Event" }
                                    button { class: "btn btn-primary btn-sm", r#type: "button", onclick: move |_| export_ringkasan(s, &ev_export), "Ekspor Ringkasan HTML" }
                                    button { class: "btn btn-danger btn-sm", r#type: "button", onclick: move |_| s.confirm.set(Some(ConfirmAction::Event(ev_del.clone()))), "Hapus Event" }
                                }
                            }
                        }

                        div { class: "summary-grid",
                            div { class: "card summary-card kpi-accent", style: "border-left-color: var(--chart-1)",
                                div { class: "summary-label", "Dana Awal" }
                                div { class: "summary-value sppd-sum-value", "{format_uang(ringkasan.dana_awal)}" }
                            }
                            div { class: "card summary-card kpi-accent", style: "border-left-color: var(--chart-5)",
                                div { class: "summary-label", "Total Alokasi Budget" }
                                div { class: "summary-value sppd-sum-value", "{format_uang(ringkasan.total_budget)}" }
                            }
                            div { class: "card summary-card kpi-accent", style: "border-left-color: var(--chart-3)",
                                div { class: "summary-label", "Transport" }
                                div { class: "summary-value sppd-sum-value", "{format_uang(ringkasan.total_transport)}" }
                            }
                            div { class: "card summary-card kpi-accent", style: "border-left-color: var(--chart-7)",
                                div { class: "summary-label", "Pengeluaran" }
                                div { class: "summary-value sppd-sum-value", "{format_uang(ringkasan.total_pengeluaran)}" }
                            }
                            div { class: "card summary-card kpi-accent", style: if ringkasan.saldo < 0.0 { "border-left-color: var(--chart-4)" } else { "border-left-color: var(--chart-2)" },
                                div { class: "summary-label", if ringkasan.saldo < 0.0 { "Saldo (minus)" } else { "Saldo" } }
                                div { class: if ringkasan.saldo < 0.0 { "summary-value sppd-sum-value danger-text" } else { "summary-value sppd-sum-value" }, "{format_uang(ringkasan.saldo)}" }
                            }
                        }

                        div { class: "doc-layout",
                            div { class: "doc-col",
                                div { class: "card doc-card",
                                    h3 { class: "doc-card-title", "SPPD & Perjalanan" }
                                    div { class: "field-row",
                                        label { class: "field", span { class: "field-label", "No. Surat SPPD" }
                                            input { class: "input", r#type: "text", value: "{s.sp_no}", placeholder: "mis. 039/SPPD/UKM/2026",
                                                oninput: move |evt| s.sp_no.set(evt.value()),
                                                onkeydown: move |evt| evt.stop_propagation() }
                                        }
                                        label { class: "field", span { class: "field-label", "Status SPPD" }
                                            select { class: "select", value: "{sp_status_now}",
                                                onchange: move |evt| s.sp_status.set(evt.value()),
                                                for st in SPPD_STATUSES {
                                                    option { key: "{st}", value: "{st}", "{sppd_status_label(st)}" }
                                                }
                                            }
                                        }
                                    }
                                    label { class: "field", span { class: "field-label", "Dana Awal Tugas" }
                                        input { class: "input", r#type: "text", inputmode: "numeric", value: "{s.sp_dana}", placeholder: "Rp 0",
                                            oninput: move |evt| s.sp_dana.set(format_rupiah_input(&evt.value())),
                                            onkeydown: move |evt| evt.stop_propagation() }
                                    }
                                    if let Some(err) = sp_error_now {
                                        div { class: "doc-notice err", role: "alert", span { "{err}" } }
                                    }
                                    div { class: "doc-actions",
                                        button { class: "btn btn-primary btn-sm", r#type: "button", onclick: move |_| save_sppd_meta(s, &event_id_meta), "Simpan SPPD" }
                                        span { class: "m-note", "Status SPPD: {sppd_status_label(&sppd.status)}" }
                                    }
                                }

                                div { class: "card doc-card",
                                    h3 { class: "doc-card-title", "Rincian Alokasi Budget" }
                                    if budgets.is_empty() {
                                        div { class: "m-empty", "Belum ada alokasi budget." }
                                    } else {
                                        div { class: "sppd-list",
                                            for b in budgets.iter() {
                                                {
                                                    let b = b.clone();
                                                    let b_del_event = event_id.clone();
                                                    let b_del_id = b.id.clone();
                                                    rsx! {
                                                        div { key: "{b.id}", class: "sppd-row",
                                                            div { class: "sppd-row-main",
                                                                div { class: "sppd-row-title",
                                                                    span { class: "badge badge-info", "{b.kategori}" }
                                                                    span { class: "badge badge-neutral", "{budget_wallet(&b.kategori, &b.wallet)}" }
                                                                    if !b.ket.is_empty() {
                                                                        span { class: "m-note", "{b.ket}" }
                                                                    }
                                                                }
                                                                span { class: "sppd-amount", "{format_uang(b.alokasi)}" }
                                                            }
                                                            button { class: "btn btn-ghost btn-sm danger-text", r#type: "button",
                                                                onclick: move |_| s.confirm.set(Some(ConfirmAction::Budget(b_del_event.clone(), b_del_id.clone()))),
                                                                "Hapus" }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                    div { class: "sppd-add-box",
                                        div { class: "field-row",
                                            label { class: "field", span { class: "field-label", "Komponen" }
                                                select { class: "select", value: "{b_kategori_now}",
                                                    onchange: move |evt| {
                                                        let val = evt.value();
                                                        if val == "E-Money" {
                                                            s.b_wallet.set("E-Money".to_string());
                                                        }
                                                        s.b_kategori.set(val);
                                                    },
                                                    for k in BUDGET_POS {
                                                        option { key: "{k}", value: "{k}", "{k}" }
                                                    }
                                                }
                                            }
                                            label { class: "field", span { class: "field-label", "Alokasi" }
                                                input { class: "input", r#type: "text", inputmode: "numeric", value: "{s.b_alokasi}", placeholder: "Rp 0",
                                                    oninput: move |evt| s.b_alokasi.set(format_rupiah_input(&evt.value())),
                                                    onkeydown: move |evt| evt.stop_propagation() }
                                            }
                                        }
                                        div { class: "field-row",
                                            label { class: "field", span { class: "field-label", "Keterangan" }
                                                input { class: "input", r#type: "text", value: "{s.b_ket}", placeholder: "Opsional",
                                                    oninput: move |evt| s.b_ket.set(evt.value()),
                                                    onkeydown: move |evt| evt.stop_propagation() }
                                            }
                                            label { class: "field", span { class: "field-label", "Wallet Tujuan" }
                                                select { class: "select", value: "{b_wallet_now}",
                                                    onchange: move |evt| s.b_wallet.set(evt.value()),
                                                    for w in WALLETS {
                                                        option { key: "{w}", value: "{w}", "{w}" }
                                                    }
                                                }
                                            }
                                        }
                                        if let Some(err) = b_error_now {
                                            div { class: "doc-notice err", role: "alert", span { "{err}" } }
                                        }
                                        div { class: "doc-actions",
                                            button { class: "btn btn-secondary btn-sm", r#type: "button", onclick: move |_| add_budget(s, &event_id_budget), "Tambah Alokasi" }
                                            span { class: "m-note", "Total alokasi: {format_uang(ringkasan.total_budget)}" }
                                        }
                                    }
                                }

                                div { class: "card doc-card",
                                    h3 { class: "doc-card-title", "Transportasi (ringkasan)" }
                                    if transports.is_empty() {
                                        div { class: "m-empty", "Belum ada data transport. Data transport dari backup/cloud web tetap ditampilkan dan dihitung di sini." }
                                    } else {
                                        div { class: "table-wrap",
                                            table { class: "data-table sppd-table",
                                                thead {
                                                    tr {
                                                        th { "Tanggal" }
                                                        th { "Leg" }
                                                        th { "Rute" }
                                                        th { "Mode" }
                                                        th { "Biaya" }
                                                    }
                                                }
                                                tbody {
                                                    for (i, t) in transports.iter().enumerate() {
                                                        tr { key: "{i}",
                                                            td { "{fallback_dash(&t.tanggal)}" }
                                                            td { "{fallback_dash(&t.leg)}" }
                                                            td { "{t.rute}" }
                                                            td { "{fallback_dash(&t.mode)}" }
                                                            td { class: "num", "{format_uang(t.total_biaya)}" }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                        p { class: "m-note", "Total transport: {format_uang(ringkasan.total_transport)}" }
                                    }
                                }
                            }

                            div { class: "doc-col",
                                div { class: "card doc-card",
                                    h3 { class: "doc-card-title", "Checklist Persiapan" }
                                    p { class: "m-note",
                                        "{ringkasan.checklist_selesai} / {ringkasan.checklist_total} item selesai · Checklist mengikuti model web: nama item adalah template bersama semua event, status dicentang per event."
                                    }
                                    if checklist.is_empty() {
                                        div { class: "m-empty", "Belum ada item checklist." }
                                    } else {
                                        div { class: "sppd-checklist",
                                            for c in checklist.iter() {
                                                {
                                                    let c = c.clone();
                                                    let item_id = c.item_id.clone();
                                                    let tpl_id = c.template_id.clone();
                                                    let tpl_nama = c.nama.clone();
                                                    let editing = ck_edit_id_now.as_deref() == Some(c.template_id.as_str());
                                                    rsx! {
                                                        div { key: "{c.item_id}", class: "sppd-check-row",
                                                            div { class: "sppd-check-main",
                                                                input { class: "sppd-check",
                                                                    r#type: "checkbox",
                                                                    checked: c.selesai,
                                                                    onchange: move |_| toggle_checklist(s, &item_id),
                                                                    onkeydown: move |evt| evt.stop_propagation() }
                                                                if editing {
                                                                    div { class: "sppd-check-edit",
                                                                        input { class: "input", r#type: "text", value: "{s.ck_edit_nama}",
                                                                            oninput: move |evt| s.ck_edit_nama.set(evt.value()),
                                                                            onkeydown: move |evt| evt.stop_propagation() }
                                                                        button { class: "btn btn-primary btn-sm", r#type: "button", onclick: move |_| save_edit_checklist(s), "Simpan" }
                                                                        button { class: "btn btn-ghost btn-sm", r#type: "button", onclick: move |_| s.ck_edit_id.set(None), "Batal" }
                                                                    }
                                                                } else {
                                                                    span { class: if c.selesai { "sppd-check-name done" } else { "sppd-check-name" }, "{c.nama}" }
                                                                    span { class: "badge badge-neutral", "{c.kategori}" }
                                                                }
                                                            }
                                                            if !editing {
                                                                div { class: "doc-actions",
                                                                    button { class: "btn btn-ghost btn-sm", r#type: "button",
                                                                        onclick: move |_| start_edit_checklist(s, &tpl_id, &tpl_nama), "Ubah" }
                                                                    button { class: "btn btn-ghost btn-sm danger-text", r#type: "button",
                                                                        onclick: move |_| s.confirm.set(Some(ConfirmAction::Checklist(c.template_id.clone()))), "Hapus" }
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                    if let Some(err) = ck_edit_error_now {
                                        div { class: "doc-notice err", role: "alert", span { "{err}" } }
                                    }
                                    div { class: "sppd-add-box",
                                        div { class: "doc-inline",
                                            input { class: "input", r#type: "text", value: "{s.ck_nama}", placeholder: "Nama item checklist baru",
                                                oninput: move |evt| s.ck_nama.set(evt.value()),
                                                onkeydown: move |evt| evt.stop_propagation() }
                                            button { class: "btn btn-secondary btn-sm", r#type: "button", onclick: move |_| add_checklist(s), "Tambah Item" }
                                        }
                                        if let Some(err) = ck_error_now {
                                            div { class: "doc-notice err", role: "alert", span { "{err}" } }
                                        }
                                        p { class: "m-note", "Tambah, ubah nama, atau hapus item berlaku untuk template checklist bersama (semua event), sesuai model data web." }
                                    }
                                }

                                div { class: "card doc-card",
                                    h3 { class: "doc-card-title", "Pengeluaran" }
                                    if expenses.is_empty() {
                                        div { class: "m-empty", "Belum ada pengeluaran manual." }
                                    } else {
                                        div { class: "sppd-list",
                                            for x in expenses.iter() {
                                                {
                                                    let x = x.clone();
                                                    let x_edit = x.clone();
                                                    let x_del = x.id.clone();
                                                    rsx! {
                                                        div { key: "{x.id}", class: "sppd-row",
                                                            div { class: "sppd-row-main",
                                                                div { class: "sppd-row-title",
                                                                    span { class: "sppd-date", "{fallback_dash(&x.tanggal)}" }
                                                                    span { class: "badge badge-info", "{x.kategori}" }
                                                                    span { class: "badge badge-neutral", "{wallet_key(&x.wallet)}" }
                                                                }
                                                                if !x.deskripsi.is_empty() {
                                                                    div { class: "m-note", "{x.deskripsi}" }
                                                                }
                                                            }
                                                            div { class: "sppd-row-side",
                                                                span { class: "sppd-amount", "{format_uang(x.jumlah)}" }
                                                                button { class: "btn btn-ghost btn-sm", r#type: "button", onclick: move |_| start_edit_expense(s, &x_edit), "Ubah" }
                                                                button { class: "btn btn-ghost btn-sm danger-text", r#type: "button",
                                                                    onclick: move |_| s.confirm.set(Some(ConfirmAction::Expense(x_del.clone()))), "Hapus" }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                        p { class: "m-note", "Total pengeluaran manual: {format_uang(ringkasan.total_pengeluaran)} (di luar transport {format_uang(ringkasan.total_transport)})." }
                                    }
                                    div { class: "sppd-add-box",
                                        div { class: "doc-card-title",
                                            if x_edit_id_now.is_some() { "Ubah Pengeluaran" } else { "Catat Pengeluaran" }
                                        }
                                        div { class: "field-row",
                                            label { class: "field", span { class: "field-label", "Kategori" }
                                                select { class: "select", value: "{x_kategori_now}",
                                                    onchange: move |evt| s.x_kategori.set(evt.value()),
                                                    for c in EXPENSE_CATEGORIES {
                                                        option { key: "{c}", value: "{c}", "{c}" }
                                                    }
                                                }
                                            }
                                            label { class: "field", span { class: "field-label", "Tanggal" }
                                                input { class: "input", r#type: "date", value: "{s.x_tanggal}",
                                                    oninput: move |evt| s.x_tanggal.set(evt.value()),
                                                    onkeydown: move |evt| evt.stop_propagation() }
                                            }
                                        }
                                        div { class: "field-row",
                                            label { class: "field", span { class: "field-label", "Deskripsi" }
                                                input { class: "input", r#type: "text", value: "{s.x_deskripsi}", placeholder: "mis. sewa meja, makan kru",
                                                    oninput: move |evt| s.x_deskripsi.set(evt.value()),
                                                    onkeydown: move |evt| evt.stop_propagation() }
                                            }
                                            label { class: "field", span { class: "field-label", "Jumlah" }
                                                input { class: "input", r#type: "text", inputmode: "numeric", value: "{s.x_jumlah}", placeholder: "Rp 0",
                                                    oninput: move |evt| s.x_jumlah.set(format_rupiah_input(&evt.value())),
                                                    onkeydown: move |evt| evt.stop_propagation() }
                                            }
                                        }
                                        label { class: "field", span { class: "field-label", "Dibayar dari Wallet" }
                                            select { class: "select", value: "{x_wallet_now}",
                                                onchange: move |evt| s.x_wallet.set(evt.value()),
                                                for w in WALLETS {
                                                    option { key: "{w}", value: "{w}", "{w}" }
                                                }
                                            }
                                        }
                                        if let Some(err) = x_error_now {
                                            div { class: "doc-notice err", role: "alert", span { "{err}" } }
                                        }
                                        div { class: "doc-actions",
                                            button { class: "btn btn-primary btn-sm", r#type: "button", onclick: move |_| submit_expense(s, &event_id_expense),
                                                if x_edit_id_now.is_some() { "Simpan Perubahan" } else { "Catat Pengeluaran" }
                                            }
                                            if x_edit_id_now.is_some() {
                                                button { class: "btn btn-secondary btn-sm", r#type: "button", onclick: move |_| cancel_edit_expense(s), "Batal" }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            } else {
                let mut events: Vec<Event> = db.events.clone();
                events.reverse();
                rsx! {
                    div { class: "sppd-list-view",
                        div { class: "toolbar",
                            button { class: "btn btn-primary", r#type: "button", onclick: move |_| open_new_event(s), "Buat Event Baru" }
                            span { class: "m-note", "{events.len()} event tersimpan · perubahan langsung disimpan ke sppd.json" }
                        }
                        if events.is_empty() {
                            div { class: "state-panel",
                                p { class: "state-title", "Belum ada event SPPD" }
                                p { "Klik \"Buat Event Baru\" untuk mencatat perjalanan dinas, lalu lengkapi budget, pengeluaran, dan checklist." }
                            }
                        } else {
                            div { class: "sppd-event-grid",
                                for ev in events {
                                    {
                                        let ev = ev.clone();
                                        let r = db.ringkasan_event(&ev.id);
                                        let ev_open_row = ev.clone();
                                        let ev_edit = ev.clone();
                                        let ev_del = ev.id.clone();
                                        let tgl = format_ymd_or_raw(&ev.tanggal_mulai);
                                        let tgl_end = format_ymd_or_raw(&ev.tanggal_selesai);
                                        let lokasi_text = if ev.lokasi.is_empty() {
                                            "-".to_string()
                                        } else {
                                            ev.lokasi.clone()
                                        };
                                        rsx! {
                                            div { key: "{ev.id}", class: "card doc-card sppd-event-card",
                                                div { class: "sppd-event-card-top",
                                                    span { class: "badge badge-info", "{event_status_label(&ev.status)}" }
                                                    span { class: "m-note", "{ev.jenis}" }
                                                }
                                                h3 { class: "sppd-event-card-title", "{ev.nama}" }
                                                p { class: "m-note", "{lokasi_text} · {tgl} → {tgl_end}" }
                                                div { class: "sppd-event-stats",
                                                    span { "Checklist {r.checklist_selesai}/{r.checklist_total}" }
                                                    span { "Pengeluaran {format_uang(r.total_pengeluaran)}" }
                                                    span { "Saldo {format_uang(r.saldo)}" }
                                                }
                                                div { class: "doc-actions",
                                                    button { class: "btn btn-primary btn-sm", r#type: "button", onclick: move |_| open_detail(s, &ev_open_row.id), "Buka Detail" }
                                                    button { class: "btn btn-secondary btn-sm", r#type: "button", onclick: move |_| open_edit_event(s, &ev_edit), "Edit" }
                                                    button { class: "btn btn-ghost btn-sm danger-text", r#type: "button",
                                                        onclick: move |_| s.confirm.set(Some(ConfirmAction::Event(ev_del.clone()))), "Hapus" }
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
    };

    let event_modal_el: Option<Element> = if ev_open_now {
        let ev_error_now = (s.ev_error)();
        let ev_status_now = (s.ev_status)();
        let editing = (s.ev_edit_id)().is_some();
        Some(rsx! {
            div { class: "modal-backdrop",
                div { class: "modal", role: "dialog", aria_modal: "true",
                    div { class: "modal-header",
                        h3 { class: "modal-title", if editing { "Edit Event" } else { "Buat Event Baru" } }
                        button { class: "btn btn-ghost btn-sm", r#type: "button", onclick: move |_| s.ev_open.set(false), "Tutup" }
                    }
                    div { class: "modal-body",
                        label { class: "field", span { class: "field-label", "Nama Event / Tugas *" }
                            input { class: "input", r#type: "text", value: "{s.ev_nama}", placeholder: "mis. MotoGP Mandalika 2026",
                                oninput: move |evt| s.ev_nama.set(evt.value()),
                                onkeydown: move |evt| evt.stop_propagation() }
                        }
                        div { class: "field-row",
                            label { class: "field", span { class: "field-label", "Kota / Lokasi Tujuan" }
                                input { class: "input", r#type: "text", value: "{s.ev_lokasi}", placeholder: "mis. Banyumas",
                                    oninput: move |evt| s.ev_lokasi.set(evt.value()),
                                    onkeydown: move |evt| evt.stop_propagation() }
                            }
                            label { class: "field", span { class: "field-label", "Jenis Tugas" }
                                input { class: "input", r#type: "text", value: "{s.ev_jenis}",
                                    oninput: move |evt| s.ev_jenis.set(evt.value()),
                                    onkeydown: move |evt| evt.stop_propagation() }
                            }
                        }
                        div { class: "field-row",
                            label { class: "field", span { class: "field-label", "Tanggal Berangkat / Mulai" }
                                input { class: "input", r#type: "date", value: "{s.ev_mulai}",
                                    oninput: move |evt| s.ev_mulai.set(evt.value()),
                                    onkeydown: move |evt| evt.stop_propagation() }
                            }
                            label { class: "field", span { class: "field-label", "Tanggal Pulang / Selesai" }
                                input { class: "input", r#type: "date", value: "{s.ev_selesai}",
                                    oninput: move |evt| s.ev_selesai.set(evt.value()),
                                    onkeydown: move |evt| evt.stop_propagation() }
                            }
                        }
                        div { class: "field-row",
                            label { class: "field", span { class: "field-label", "Peran PIC" }
                                input { class: "input", r#type: "text", value: "{s.ev_peran}",
                                    oninput: move |evt| s.ev_peran.set(evt.value()),
                                    onkeydown: move |evt| evt.stop_propagation() }
                            }
                            label { class: "field", span { class: "field-label", "Status" }
                                select { class: "select", value: "{ev_status_now}",
                                    onchange: move |evt| s.ev_status.set(evt.value()),
                                    for st in EVENT_STATUSES {
                                        option { key: "{st}", value: "{st}", "{event_status_label(st)}" }
                                    }
                                }
                            }
                        }
                        label { class: "field", span { class: "field-label", "Catatan" }
                            textarea { class: "textarea", value: "{s.ev_catatan}",
                                oninput: move |evt| s.ev_catatan.set(evt.value()),
                                onkeydown: move |evt| evt.stop_propagation() }
                        }
                        if let Some(err) = ev_error_now {
                            div { class: "doc-notice err", role: "alert", span { "{err}" } }
                        }
                    }
                    div { class: "modal-footer",
                        button { class: "btn btn-secondary", r#type: "button", onclick: move |_| s.ev_open.set(false), "Batal" }
                        button { class: "btn btn-primary", r#type: "button", onclick: move |_| submit_event_form(s),
                            if editing { "Simpan Perubahan" } else { "Simpan" }
                        }
                    }
                }
            }
        })
    } else {
        None
    };

    let confirm_el: Option<Element> = confirm_now.map(|action| {
        let message = match &action {
            ConfirmAction::Event(_) => "Hapus event ini? Data SPPD, budget, transport, pengeluaran, dan checklist event ikut terhapus.".to_string(),
            ConfirmAction::Expense(_) => "Hapus pengeluaran ini?".to_string(),
            ConfirmAction::Budget(_, _) => "Hapus alokasi budget ini?".to_string(),
            ConfirmAction::Checklist(tpl) => {
                let nama = match &db_state {
                    Ok(db) => db
                        .checklist_templates
                        .iter()
                        .find(|t| t.id == *tpl)
                        .map(|t| t.nama.clone())
                        .unwrap_or_else(|| "ini".to_string()),
                    Err(_) => "ini".to_string(),
                };
                format!("Hapus item checklist \"{nama}\"? Karena item adalah template bersama, item ini dihapus dari semua event.")
            }
        };
        rsx! {
            div { class: "modal-backdrop",
                div { class: "modal modal-sm", role: "dialog", aria_modal: "true",
                    div { class: "modal-header",
                        h3 { class: "modal-title", "Konfirmasi Hapus" }
                    }
                    p { class: "modal-message", "{message}" }
                    div { class: "modal-footer",
                        button { class: "btn btn-secondary", r#type: "button", onclick: move |_| s.confirm.set(None), "Batal" }
                        button { class: "btn btn-danger", r#type: "button", onclick: move |_| run_confirm(s), "Hapus" }
                    }
                }
            }
        }
    });

    rsx! {
        div { class: "tool-doc tool-sppd",
            div { class: "doc-head",
                p { class: "m-sub",
                    "Data tersimpan lokal di "
                    code { "{storage_path().display()}" }
                    ". Ekspor ringkasan berupa HTML."
                }
            }

            if let Some((ok, text)) = notice_now {
                div { class: if ok { "doc-notice sppd-notice-wide ok" } else { "doc-notice sppd-notice-wide err" }, role: if ok { "status" } else { "alert" },
                    span { "{text}" }
                    button { class: "btn btn-ghost btn-sm", r#type: "button", onclick: move |_| s.notice.set(None), "Tutup" }
                }
            }

            {content}

            if let Some(el) = event_modal_el {
                {el}
            }
            if let Some(el) = confirm_el {
                {el}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir() -> std::path::PathBuf {
        use std::sync::atomic::{AtomicU64, Ordering};
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!(
            "reynahub-sppd-test-{}-{}",
            std::process::id(),
            n
        ));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn sample_event(db: &mut SppdDb, nama: &str) -> String {
        db.save_event(
            &EventDraft {
                nama: nama.to_string(),
                lokasi: "Banyumas".to_string(),
                jenis: "Booth Event Balapan".to_string(),
                peran_pic: "PIC Booth".to_string(),
                tanggal_mulai: "2026-07-03".to_string(),
                tanggal_selesai: "2026-07-05".to_string(),
                status: "draft".to_string(),
                catatan: "Catatan uji".to_string(),
            },
            None,
            "2026-06-19",
        )
        .expect("event valid")
    }

    fn sample_expense() -> ExpenseDraft {
        ExpenseDraft {
            kategori: "Konsumsi".to_string(),
            tanggal: "2026-07-03".to_string(),
            deskripsi: "Makan kru".to_string(),
            jumlah: 75000.0,
            wallet: "Kas".to_string(),
        }
    }

    #[test]
    fn rupiah_and_wallet_helpers() {
        assert_eq!(format_uang(2190907.0), "Rp 2.190.907");
        assert_eq!(format_uang(-50000.0), "Rp -50.000");
        assert_eq!(format_uang_input(150000.0), "150.000");
        assert_eq!(parse_rupiah("Rp 1.500.000"), 1500000.0);
        assert_eq!(wallet_key("Bank"), "Bank");
        assert_eq!(wallet_key("qris"), "Kas");
        assert_eq!(wallet_key(""), "Kas");
        assert_eq!(wallet_key("E-Money"), "E-Money");
        assert_eq!(budget_wallet("E-Money", "Bank"), "E-Money");
        assert_eq!(budget_wallet("Penginapan", "QRIS"), "QRIS");
        assert_eq!(budget_wallet("Penginapan", "tak-dikenal"), "Kas");
    }

    #[test]
    fn builtin_checklist_matches_web_count_and_order() {
        let db = SppdDb::default();
        assert_eq!(db.checklist_templates.len(), 24);
        assert_eq!(db.checklist_templates[0].id, "ckt-01");
        assert_eq!(db.checklist_templates[0].kategori, "Dokumen");
        assert_eq!(db.checklist_templates[23].id, "ckt-24");
        assert_eq!(db.checklist_templates[23].urutan, 24);
        assert!(db.checklist_templates.iter().all(|t| t.user_id == "u1"));
        assert_eq!(db.settings["tarifKm"], 4500);
    }

    #[test]
    fn event_validation_and_crud_preserves_unknown_fields() {
        let mut db = SppdDb::default();
        let mut bad = EventDraft {
            nama: " ".to_string(),
            status: "draft".to_string(),
            ..EventDraft::default()
        };
        assert!(db.save_event(&bad, None, "2026-06-19").is_err());
        bad.nama = "Event A".to_string();
        bad.tanggal_mulai = "2026-07-05".to_string();
        bad.tanggal_selesai = "2026-07-03".to_string();
        assert!(db.save_event(&bad, None, "2026-06-19").is_err());
        bad.tanggal_mulai = "bukan".to_string();
        bad.tanggal_selesai = String::new();
        assert!(db.save_event(&bad, None, "2026-06-19").is_err());
        bad.tanggal_mulai = String::new();
        bad.status = "ngawur".to_string();
        assert!(db.save_event(&bad, None, "2026-06-19").is_err());

        let id = sample_event(&mut db, "Event A");
        assert_eq!(db.events.len(), 1);
        assert_eq!(db.events[0].created_at, "2026-06-19");
        assert_eq!(db.events[0].user_id, "u1");
        assert_eq!(db.checklist_view(&id).len(), 24);

        // Field asing web (createdAt/updatedAt/extra) tidak hilang saat edit.
        db.events[0].extra.insert("customField".to_string(), json!(42));
        db.events[0].created_at = "2026-01-01".to_string();
        let edit_draft = EventDraft {
            nama: "Event A Revisi".to_string(),
            lokasi: "Cilacap".to_string(),
            jenis: "Bazar".to_string(),
            peran_pic: "Koordinator".to_string(),
            tanggal_mulai: "2026-07-04".to_string(),
            tanggal_selesai: "2026-07-06".to_string(),
            status: "berjalan".to_string(),
            catatan: "Revisi".to_string(),
        };
        db.save_event(&edit_draft, Some(&id), "2026-07-04").expect("edit valid");
        let ev = db.get_event(&id).expect("event ada");
        assert_eq!(ev.nama, "Event A Revisi");
        assert_eq!(ev.status, "berjalan");
        assert_eq!(ev.created_at, "2026-01-01");
        assert_eq!(ev.updated_at, "2026-07-04");
        assert_eq!(ev.extra.get("customField"), Some(&json!(42)));
        assert!(db.save_event(&edit_draft, Some("tidak-ada"), "2026-07-04").is_err());
    }

    #[test]
    fn delete_event_cascades_like_web() {
        let mut db = SppdDb::default();
        let id = sample_event(&mut db, "Event Hapus");
        let other = sample_event(&mut db, "Event Lain");
        db.save_sppd_meta(&id, "001/SPPD", "draft", 100000.0).expect("sppd");
        db.add_budget_item(&id, "Penginapan", 50000.0, "", "Kas").expect("budget");
        db.add_expense(&id, &sample_expense(), None).expect("expense");
        db.transports.push(json!({ "id": "tr-1", "eventId": id, "totalBiaya": 20000 }));
        db.transports.push(json!({ "id": "tr-2", "eventId": other, "totalBiaya": 5000 }));
        db.sales.push(json!({ "id": "sa-1", "eventId": id, "total": 1000 }));
        db.kas_adj.push(json!({ "id": "ka-1", "eventId": id, "jumlah": 50 }));
        db.extra.insert("sppdWizard".to_string(), json!({ "keep": true }));

        assert!(db.delete_event(&id));
        assert!(!db.delete_event(&id));
        assert_eq!(db.events.len(), 1);
        assert_eq!(db.events[0].id, other);
        assert!(db.sppd.is_empty());
        assert!(db.expenses.is_empty());
        assert!(db.transports.len() == 1 && db.transports[0]["eventId"] == other);
        assert!(db.sales.is_empty());
        assert!(db.kas_adj.is_empty());
        assert!(db
            .checklist_items
            .iter()
            .all(|c| c.event_id == other));
        assert_eq!(db.checklist_view(&other).len(), 24);
        assert_eq!(db.extra.get("sppdWizard"), Some(&json!({ "keep": true })));
    }

    #[test]
    fn checklist_toggle_add_rename_delete() {
        let mut db = SppdDb::default();
        let id = sample_event(&mut db, "Event Cek");
        let view = db.checklist_view(&id);
        assert_eq!(view.len(), 24);
        assert!(view.iter().all(|c| !c.selesai));

        let first_item = view[0].item_id.clone();
        let done = db.toggle_checklist_item(&first_item, "2026-07-01").expect("toggle");
        assert!(done);
        let view = db.checklist_view(&id);
        assert!(view[0].selesai);
        assert_eq!(view[0].updated_at, "2026-07-01");
        assert_eq!(db.ringkasan_event(&id).checklist_selesai, 1);
        assert_eq!(db.ringkasan_event(&id).checklist_total, 24);
        assert!(!db.toggle_checklist_item(&first_item, "2026-07-02").expect("toggle balik"));
        assert_eq!(db.ringkasan_event(&id).checklist_selesai, 0);
        assert!(db.toggle_checklist_item("tidak-ada", "2026-07-02").is_err());

        // Tambah template: item baru muncul untuk semua event.
        let other = sample_event(&mut db, "Event Dua");
        let new_id = db.add_checklist_template("  Bawa tenda  ", "2026-07-02").expect("tambah");
        assert!(db.add_checklist_template("  ", "2026-07-02").is_err());
        assert_eq!(db.checklist_view(&id).len(), 25);
        assert_eq!(db.checklist_view(&other).len(), 25);
        let last = db.checklist_view(&id).pop().expect("item baru");
        assert_eq!(last.template_id, new_id);
        assert_eq!(last.nama, "Bawa tenda");
        assert_eq!(last.kategori, "Kustom");

        db.rename_checklist_template(&new_id, "Bawa tenda & meja").expect("rename");
        assert!(db.rename_checklist_template(&new_id, " ").is_err());
        assert_eq!(db.checklist_view(&id).pop().expect("item").nama, "Bawa tenda & meja");

        assert!(db.delete_checklist_template(&new_id));
        assert_eq!(db.checklist_view(&id).len(), 24);
        assert_eq!(db.checklist_view(&other).len(), 24);
        assert!(!db
            .checklist_items
            .iter()
            .any(|c| c.template_id == new_id));
        assert!(!db.delete_checklist_template(&new_id));
    }

    #[test]
    fn expense_crud_validation_and_wallet_normalization() {
        let mut db = SppdDb::default();
        let id = sample_event(&mut db, "Event Uang");
        let mut bad = sample_expense();
        bad.jumlah = 0.0;
        assert!(db.add_expense(&id, &bad, None).is_err());
        bad.jumlah = 1000.0;
        bad.tanggal = "2026-13-99".to_string();
        assert!(db.add_expense(&id, &bad, None).is_err());
        bad.tanggal = "2026-07-03".to_string();
        bad.wallet = "qris".to_string();
        db.add_expense(&id, &bad, None).expect("expense valid");
        assert_eq!(db.expenses.len(), 1);
        let exp_id = db.expenses[0].id.clone();
        assert_eq!(db.expenses[0].wallet, "Kas");
        assert!(db.expenses[0].id.starts_with("exp-"));

        // Field bukti/custom dipertahankan saat edit.
        db.expenses[0].bukti_link = "https://drive.example/1".to_string();
        db.expenses[0].extra.insert("x".to_string(), json!("y"));
        let mut edit = sample_expense();
        edit.kategori = "Operasional".to_string();
        edit.deskripsi = "Sewa meja".to_string();
        edit.jumlah = 125000.0;
        edit.wallet = "Bank".to_string();
        db.add_expense(&id, &edit, Some(&exp_id)).expect("edit expense");
        let exp = &db.expenses[0];
        assert_eq!(exp.id, exp_id);
        assert_eq!(exp.kategori, "Operasional");
        assert_eq!(exp.deskripsi, "Sewa meja");
        assert_eq!(exp.jumlah, 125000.0);
        assert_eq!(exp.wallet, "Bank");
        assert_eq!(exp.bukti_link, "https://drive.example/1");
        assert_eq!(exp.extra.get("x"), Some(&json!("y")));
        assert!(db.add_expense(&id, &edit, Some("tidak-ada")).is_err());

        assert!(db.delete_expense(&exp_id));
        assert!(db.expenses.is_empty());
        assert!(!db.delete_expense(&exp_id));
    }

    #[test]
    fn budget_and_ringkasan_follow_web_formulas() {
        let mut db = SppdDb::default();
        let id = sample_event(&mut db, "Event Finansial");
        let other = sample_event(&mut db, "Event Lain");
        assert!(db.add_budget_item(&id, "Penginapan", 0.0, "", "Kas").is_err());
        assert!(db.add_budget_item(&id, " ", 1000.0, "", "Kas").is_err());
        db.save_sppd_meta(&id, " 039/SPPD/UKM/2026 ", "disetujui", 500000.0).expect("meta");
        db.add_budget_item(&id, "Penginapan", 300000.0, "2 malam", "Bank").expect("budget 1");
        db.add_budget_item(&id, "E-Money", 200000.0, "saldo", "Kas").expect("budget 2");
        db.add_expense(&id, &sample_expense(), None).expect("expense");
        db.transports.push(json!({ "id": "tr-1", "eventId": id, "totalBiaya": 25000 }));
        db.transports.push(json!({ "id": "tr-2", "eventId": id, "totalBiaya": "10000" }));
        db.transports.push(json!({ "id": "tr-3", "eventId": other, "totalBiaya": 999999 }));
        db.sales.push(json!({ "id": "sa-1", "eventId": id, "total": 100000 }));
        db.kas_adj.push(json!({ "id": "ka-1", "eventId": id, "jumlah": -10000 }));

        let r = db.ringkasan_event(&id);
        assert_eq!(r.dana_awal, 500000.0);
        assert_eq!(r.total_budget, 500000.0);
        assert_eq!(r.total_transport, 35000.0);
        assert_eq!(r.total_pengeluaran, 75000.0);
        assert_eq!(r.total_penjualan, 100000.0);
        assert_eq!(r.total_kas_adj, -10000.0);
        // saldo = dana awal + penjualan + penyesuaian - transport - pengeluaran
        assert_eq!(r.saldo, 500000.0 + 100000.0 - 10000.0 - 35000.0 - 75000.0);

        let budget_id = {
            let sppd = db.get_sppd(&id).expect("sppd");
            assert_eq!(sppd.no_surat, "039/SPPD/UKM/2026");
            assert_eq!(sppd.status, "disetujui");
            assert_eq!(sppd.tujuan, "Banyumas");
            assert_eq!(sppd.kegiatan, "Event Finansial");
            assert_eq!(sppd.budget.len(), 2);
            let em = sppd.budget.iter().find(|b| b.kategori == "E-Money").expect("em");
            assert_eq!(em.wallet, "E-Money");
            sppd.budget[0].id.clone()
        };
        assert!(db.save_sppd_meta(&id, "", "ngawur", 0.0).is_err());
        assert!(db.save_sppd_meta(&id, "", "draft", -1.0).is_err());
        assert!(db.save_sppd_meta("tidak-ada", "", "draft", 0.0).is_err());

        assert!(db.delete_budget_item(&id, &budget_id));
        assert!(!db.delete_budget_item(&id, &budget_id));
        assert_eq!(db.ringkasan_event(&id).total_budget, 200000.0);

        let empty = db.ringkasan_event("tidak-ada");
        assert_eq!(empty.saldo, 0.0);
        assert_eq!(empty.checklist_total, 0);
    }

    #[test]
    fn serialization_roundtrip_is_web_compatible() {
        let mut db = SppdDb::default();
        db.extra.insert("sppdWizard".to_string(), json!({ "evt-1": { "status": "draft" } }));
        let id = sample_event(&mut db, "Event Serialisasi");
        db.save_sppd_meta(&id, "001/SPPD", "draft", 100000.0).expect("meta");
        db.add_budget_item(&id, "BBM & Tol", 300000.0, "bensin", "Kas").expect("budget");
        db.add_expense(&id, &sample_expense(), None).expect("expense");
        db.transports.push(json!({ "id": "tr-1", "eventId": id, "leg": "Berangkat", "mode": "pribadi", "ruteAsal": "Cilacap", "ruteTujuan": "Banyumas", "totalBiaya": 300000, "detail": { "jarakKm": 100 } }));
        db.sales.push(json!({ "id": "sa-1", "eventId": id, "total": 50000 }));
        db.milestones.push(json!({ "id": "ms-1", "eventId": id, "judul": "Persiapan" }));
        db.item_cats.push(json!({ "id": "mcat-01", "nama": "Kelistrikan" }));
        let title_item = db.checklist_items.iter().find(|c| c.event_id == id).expect("item").id.clone();
        db.toggle_checklist_item(&title_item, "2026-07-01").expect("toggle");

        let text = serde_json::to_string(&db).expect("serialize");
        let v: Value = serde_json::from_str(&text).expect("json valid");
        for key in [
            "events",
            "sppd",
            "transports",
            "products",
            "eventProducts",
            "sales",
            "expenses",
            "milestones",
            "kasAdj",
            "danaCair",
            "prepItems",
            "checklistTemplates",
            "checklistItems",
            "itemCats",
            "itemTemplates",
            "settings",
        ] {
            assert!(v.get(key).is_some(), "key web {key} harus ada");
        }
        assert_eq!(v["events"][0]["nama"], "Event Serialisasi");
        assert_eq!(v["events"][0]["tanggalMulai"], "2026-07-03");
        assert_eq!(v["events"][0]["peranPic"], "PIC Booth");
        assert_eq!(v["events"][0]["createdAt"], "2026-06-19");
        assert_eq!(v["sppd"][0]["eventId"], id);
        assert_eq!(v["sppd"][0]["danaAwal"], 100000.0);
        assert_eq!(v["sppd"][0]["budget"][0]["kategori"], "BBM & Tol");
        assert_eq!(v["expenses"][0]["eventId"], id);
        assert_eq!(v["expenses"][0]["jumlah"], 75000.0);
        assert_eq!(v["checklistItems"][0]["templateId"], "ckt-01");
        assert_eq!(v["checklistItems"][0]["updatedAt"], "2026-07-01");
        assert_eq!(v["transports"][0]["detail"]["jarakKm"], 100);
        assert_eq!(v["sppdWizard"]["evt-1"]["status"], "draft");
        assert_eq!(v["settings"]["tarifKm"], 4500);

        let back: SppdDb = serde_json::from_str(&text).expect("deserialize");
        assert_eq!(back, db);
    }

    #[test]
    fn legacy_web_backup_without_new_keys_loads_with_defaults() {
        let raw = r#"{
            "events": [{"id":"evt-1","nama":"Lama","lokasi":"Semarang","status":"draft","tanggalMulai":"2026-01-01"}],
            "sppd": [{"id":"sp-1","eventId":"evt-1","danaAwal":1000,"budget":[{"id":"b1","kategori":"Kas Kecil","alokasi":500}]}],
            "customTop": {"a": 1}
        }"#;
        let mut db: SppdDb = serde_json::from_str(raw).expect("parse backup lama");
        assert_eq!(db.events.len(), 1);
        assert_eq!(db.get_sppd("evt-1").expect("sppd").dana_awal, 1000.0);
        assert_eq!(db.extra.get("customTop"), Some(&json!({ "a": 1 })));
        assert!(db.checklist_templates.is_empty());
        assert!(db.expenses.is_empty());
        db.ensure_defaults();
        assert_eq!(db.checklist_templates.len(), 24);
        assert_eq!(db.checklist_view("evt-1").len(), 24);
        assert_eq!(db.ringkasan_event("evt-1").dana_awal, 1000.0);
        let text = serde_json::to_string(&db).expect("serialize");
        assert!(text.contains("customTop"));
    }

    #[test]
    fn local_file_storage_roundtrip_and_corrupt_file() {
        let dir = temp_dir();
        let mut db = load_db_from(&dir).expect("file belum ada = db baru");
        assert_eq!(db.checklist_templates.len(), 24);
        assert!(db.events.is_empty());

        let id = sample_event(&mut db, "Event File");
        db.add_expense(&id, &sample_expense(), None).expect("expense");
        save_db_to(&dir, &db).expect("simpan");
        assert!(dir.join(SPPD_FILE).exists());
        let loaded = load_state_from(&dir).expect("muat ulang");
        assert_eq!(loaded, db);
        assert_eq!(loaded.expenses.len(), 1);
        let raw = std::fs::read_to_string(dir.join(SPPD_FILE)).expect("baca");
        assert!(raw.contains("\"checklistTemplates\""));
        assert!(raw.contains("\"tanggalMulai\": \"2026-07-03\""));

        std::fs::write(dir.join(SPPD_FILE), "{ bukan json").expect("tulis rusak");
        let err = load_db_from(&dir).expect_err("json rusak harus error");
        assert!(err.contains("tidak dapat dibaca"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn transport_views_and_html_escaped_summary() {
        let mut db = SppdDb::default();
        let id = db
            .save_event(
                &EventDraft {
                    nama: "<script>alert(1)</script> & Event".to_string(),
                    lokasi: "Banyumas".to_string(),
                    jenis: "Booth".to_string(),
                    peran_pic: "PIC".to_string(),
                    tanggal_mulai: "2026-07-03".to_string(),
                    tanggal_selesai: "2026-07-05".to_string(),
                    status: "disetujui".to_string(),
                    catatan: "<b>Catatan</b>".to_string(),
                },
                None,
                "2026-06-19",
            )
            .expect("event");
        db.save_sppd_meta(&id, "001/SPPD", "disetujui", 500000.0).expect("meta");
        db.add_budget_item(&id, "BBM & Tol", 300000.0, "bensin", "Kas").expect("budget");
        db.add_expense(&id, &sample_expense(), None).expect("expense");
        db.transports.push(json!({
            "id": "tr-1", "eventId": id, "leg": "Berangkat", "mode": "pribadi",
            "ruteAsal": "Cilacap", "ruteTujuan": "Banyumas", "totalBiaya": 35000, "wallet": "Kas"
        }));
        let views = transport_views(&db, &id);
        assert_eq!(views.len(), 1);
        assert_eq!(views[0].rute, "Cilacap → Banyumas");
        assert_eq!(views[0].total_biaya, 35000.0);
        assert_eq!(views[0].mode, "pribadi");
        assert!(transport_views(&db, "tidak-ada").is_empty());

        let item = db.checklist_view(&id)[0].item_id.clone();
        db.toggle_checklist_item(&item, "2026-07-01").expect("toggle");
        let event = db.get_event(&id).expect("event").clone();
        let html = build_ringkasan_html(&db, &event);
        assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt; &amp; Event"));
        assert!(html.contains("&lt;b&gt;Catatan&lt;/b&gt;"));
        assert!(!html.contains("<script>alert(1)</script>"));
        assert!(html.contains("Rp 500.000"));
        assert!(html.contains("Rp 300.000"));
        assert!(html.contains("Rp 75.000"));
        assert!(html.contains("Rp 35.000"));
        assert!(html.contains("Saldo"));
        assert!(html.contains("1 / 24") || html.contains("1 dari 24"));
        assert!(html.contains("[x] SPPD dibuat"));
        assert!(html.contains("[ ] SPPD disetujui atasan"));
        assert!(html.contains("Cilacap → Banyumas"));
    }

    #[test]
    fn new_id_is_unique_and_prefixed() {
        let mut seen = std::collections::HashSet::new();
        for _ in 0..200 {
            let id = new_id("evt");
            assert!(id.starts_with("evt-"));
            assert!(seen.insert(id));
        }
    }
}
