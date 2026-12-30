use dioxus::prelude::*;
use serde::Deserialize;
use serde_json::Value;

use crate::config::{SUPABASE_ANON_KEY, SUPABASE_URL};
use crate::core::date::{format_ymd_long, now_wib, parse_ymd, today_wib};
use crate::core::http::{friendly_error, http_client, status_error};
use crate::core::print::{escape_html, print_html};
use crate::core::storage::{app_data_dir, read_file_in, write_file_in};

pub const PPN_PERSEN: f64 = 11.0;
pub const SEQ_DIGITS: usize = 4;
pub const DEFAULT_PENJUAL_NAMA: &str = "Supersub";
pub const DEFAULT_PENJUAL_ALAMAT: &str =
    "Jl. Jatihandap No.108, Jatihandap, Kec. Mandalajati, Kota Bandung, Jawa Barat 40193, Indonesia";
pub const DEFAULT_PENJUAL_HP: &str = "+62 813-2856-7221";

// ---------------------------------------------------------------------------
// Logika murni (diuji unit test)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Produk {
    #[serde(default)]
    pub sku: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub harga: Option<f64>,
    #[serde(default)]
    pub harga_asli: Option<f64>,
}

impl Produk {
    pub fn harga(&self) -> f64 {
        self.harga.unwrap_or(0.0)
    }

    pub fn harga_asli(&self) -> f64 {
        self.harga_asli.unwrap_or(0.0)
    }
}

pub fn parse_produk(value: &Value) -> Result<Vec<Produk>, String> {
    let arr = value
        .as_array()
        .ok_or_else(|| "Format katalog produk dari server tidak dikenali.".to_string())?;
    let rows: Vec<Produk> = serde_json::from_value(Value::Array(arr.clone()))
        .map_err(|e| format!("Format katalog produk dari server tidak dikenali: {e}"))?;
    Ok(rows
        .into_iter()
        .filter(|p| !p.name.trim().is_empty())
        .collect())
}

pub fn cari_produk<'a>(catalog: &'a [Produk], query: &str) -> Option<&'a Produk> {
    let q = query.trim();
    if q.is_empty() {
        return None;
    }
    catalog
        .iter()
        .find(|p| p.name.eq_ignore_ascii_case(q) || p.sku.eq_ignore_ascii_case(q))
}

pub fn parse_angka(raw: &str) -> f64 {
    raw.trim()
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .unwrap_or(0.0)
}

/// Hanya angka dan `+`; `+` hanya di posisi pertama (sama seperti web).
pub fn sanitize_telp(raw: &str) -> String {
    let mut out = String::new();
    for ch in raw.chars() {
        if ch.is_ascii_digit() {
            out.push(ch);
        } else if ch == '+' {
            out.push('+');
        }
    }
    let has_plus = out.contains('+');
    let digits: String = out.chars().filter(|c| *c != '+').collect();
    if has_plus {
        format!("+{digits}")
    } else {
        digits
    }
}

/// Diskon % dari harga asli vs harga jual, 1 desimal (235000 -> 200000 = 14.9).
pub fn diskon_persen(jual: f64, asli: f64) -> f64 {
    if !(jual > 0.0) || !(asli > jual) {
        return 0.0;
    }
    ((asli - jual) / asli * 1000.0).round() / 10.0
}

pub fn format_diskon_input(persen: f64) -> String {
    if !persen.is_finite() || persen <= 0.0 {
        "0".to_string()
    } else if (persen.fract()).abs() < 1e-9 {
        format!("{persen:.0}")
    } else {
        let s = format!("{persen:.1}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

pub fn format_harga_input(nilai: f64) -> String {
    if !nilai.is_finite() || nilai <= 0.0 {
        String::new()
    } else if (nilai.fract()).abs() < 1e-9 {
        format!("{nilai:.0}")
    } else {
        let s = format!("{nilai:.2}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

pub fn format_int_dots(n: i64) -> String {
    let negative = n < 0;
    let digits = n.abs().to_string();
    let mut out = String::new();
    let len = digits.len();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (len - i) % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    if negative {
        format!("-{out}")
    } else {
        out
    }
}

pub fn format_rp(v: f64) -> String {
    if !v.is_finite() {
        return "Rp 0".to_string();
    }
    let rounded = v.round() as i64;
    if rounded < 0 {
        format!("-Rp {}", format_int_dots(rounded.abs()))
    } else {
        format!("Rp {}", format_int_dots(rounded))
    }
}

pub fn esc(s: &str) -> String {
    escape_html(s)
}

#[derive(Clone, Debug, PartialEq)]
pub struct FakturItem {
    pub produk: String,
    pub sku: String,
    pub qty: f64,
    pub satuan: String,
    pub harga: f64,
    pub diskon: f64,
}

impl Default for FakturItem {
    fn default() -> Self {
        Self {
            produk: String::new(),
            sku: String::new(),
            qty: 0.0,
            satuan: "pcs".to_string(),
            harga: 0.0,
            diskon: 0.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct FakturRow {
    pub produk: String,
    pub sku: String,
    pub qty: i64,
    pub satuan: String,
    pub harga: f64,
    pub diskon_p: f64,
    pub jumlah: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FakturHitung {
    pub rows: Vec<FakturRow>,
    pub subtotal: i64,
    pub ppn: i64,
    pub ongkir: i64,
    pub diskon_total: i64,
    pub total: i64,
}

pub fn jumlah_baris(qty: f64, harga: f64, diskon: f64) -> i64 {
    let q = if qty.is_finite() {
        qty.floor().max(0.0)
    } else {
        0.0
    };
    let h = if harga.is_finite() { harga.max(0.0) } else { 0.0 };
    let d = if diskon.is_finite() {
        diskon.clamp(0.0, 100.0)
    } else {
        0.0
    };
    (q * h * (1.0 - d / 100.0)).round() as i64
}

pub fn hitung_faktur(items: &[FakturItem], ongkir: f64) -> FakturHitung {
    let ongkir_ok = if ongkir.is_finite() {
        ongkir.max(0.0).round() as i64
    } else {
        0
    };
    let mut rows = Vec::with_capacity(items.len());
    for it in items {
        let qty = if it.qty.is_finite() {
            it.qty.floor().max(0.0) as i64
        } else {
            0
        };
        let harga = if it.harga.is_finite() {
            it.harga.max(0.0)
        } else {
            0.0
        };
        let diskon_p = if it.diskon.is_finite() {
            it.diskon.clamp(0.0, 100.0)
        } else {
            0.0
        };
        let satuan = if it.satuan.trim().is_empty() {
            "pcs".to_string()
        } else {
            it.satuan.trim().to_string()
        };
        let jumlah = jumlah_baris(qty as f64, harga, diskon_p);
        rows.push(FakturRow {
            produk: it.produk.clone(),
            sku: it.sku.clone(),
            qty,
            satuan,
            harga,
            diskon_p,
            jumlah,
        });
    }
    let subtotal: i64 = rows.iter().map(|r| r.jumlah).sum();
    let ppn = (subtotal as f64 * PPN_PERSEN / 100.0).round() as i64;
    let diskon_total: i64 = rows
        .iter()
        .map(|r| (r.qty as f64 * r.harga * r.diskon_p / 100.0).round() as i64)
        .sum();
    FakturHitung {
        rows,
        subtotal,
        ppn,
        ongkir: ongkir_ok,
        diskon_total,
        total: subtotal + ppn + ongkir_ok,
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Penjual {
    pub nama: String,
    pub alamat: String,
    pub hp: String,
    pub npwp: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pembeli {
    pub nama: String,
    pub alamat: String,
    pub hp: String,
    pub email: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct FakturData {
    pub penjual: Penjual,
    pub pembeli: Pembeli,
    pub fak_no: String,
    pub fak_status: String,
    pub fak_tanggal: String,
    pub fak_jatuh_tempo: String,
    pub fak_catatan: String,
    pub ongkir: f64,
    pub items: Vec<FakturItem>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ItemDraft {
    pub produk: String,
    pub qty: String,
    pub satuan: String,
    pub harga: String,
    pub diskon: String,
}

impl ItemDraft {
    pub fn baru() -> Self {
        Self {
            produk: String::new(),
            qty: "1".to_string(),
            satuan: "pcs".to_string(),
            harga: String::new(),
            diskon: "0".to_string(),
        }
    }
}

pub fn collect_items(rows: &[ItemDraft], catalog: &[Produk]) -> Vec<FakturItem> {
    let mut items = Vec::new();
    for row in rows {
        let produk = row.produk.trim().to_string();
        if produk.is_empty() {
            continue;
        }
        let qty = parse_angka(&row.qty).floor();
        if !(qty > 0.0) {
            continue;
        }
        let matched = cari_produk(catalog, &produk);
        let sku = matched.map(|p| p.sku.clone()).unwrap_or_default();
        let satuan = if row.satuan.trim().is_empty() {
            "pcs".to_string()
        } else {
            row.satuan.trim().to_string()
        };
        items.push(FakturItem {
            produk,
            sku,
            qty,
            satuan,
            harga: parse_angka(&row.harga).max(0.0),
            diskon: parse_angka(&row.diskon).clamp(0.0, 100.0),
        });
    }
    items
}

pub fn valid_nomor_faktur(no: &str) -> bool {
    let s = no.trim();
    let Some(rest) = s.strip_prefix("INV-") else {
        return false;
    };
    let mut parts = rest.split('-');
    let (Some(tanggal), Some(seq), None) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    tanggal.len() == 8
        && tanggal.bytes().all(|b| b.is_ascii_digit())
        && (1..=10).contains(&seq.len())
        && seq.bytes().all(|b| b.is_ascii_digit())
}

pub fn validasi_faktur(d: &FakturData) -> Result<(), String> {
    if d.fak_no.trim().is_empty()
        || d.pembeli.nama.trim().is_empty()
        || d.items.is_empty()
    {
        return Err("Lengkapi nomor faktur, pembeli, dan minimal 1 produk.".to_string());
    }
    if !valid_nomor_faktur(&d.fak_no) {
        return Err("Format nomor faktur harus INV-YYYYMMDD-NNNN.".to_string());
    }
    let tanpa_harga = d.items.iter().filter(|r| !(r.harga > 0.0)).count();
    if tanpa_harga > 0 {
        return Err(format!(
            "Ada produk belum diisi harga ({tanpa_harga} baris)."
        ));
    }
    Ok(())
}

pub fn format_nomor_faktur(tanggal_key: &str, seq: i64) -> String {
    format!(
        "INV-{}-{:0width$}",
        tanggal_key,
        seq.max(0),
        width = SEQ_DIGITS
    )
}

pub fn tanggal_key_wib() -> String {
    now_wib().format("%Y%m%d").to_string()
}

/// Ambil nomor urut harian dari folder data aplikasi, naikkan satu, lalu simpan.
pub fn nomor_faktur_berikutnya(tanggal_key: &str) -> String {
    let dir = app_data_dir();
    let file = format!("faktur-seq-{tanggal_key}.txt");
    let prev = read_file_in(&dir, &file)
        .and_then(|s| s.trim().parse::<i64>().ok())
        .unwrap_or(0)
        .max(0);
    let seq = prev + 1;
    let _ = write_file_in(&dir, &file, &seq.to_string());
    format_nomor_faktur(tanggal_key, seq)
}

pub fn jatuh_tempo_default(tanggal_iso: &str) -> String {
    parse_ymd(tanggal_iso)
        .and_then(|d| d.checked_add_signed(chrono::Duration::days(14)))
        .map(|d| d.format("%Y-%m-%d").to_string())
        .unwrap_or_default()
}

fn nama_depan(nama: &str) -> String {
    nama.split_whitespace().next().unwrap_or("").to_string()
}

pub fn build_invoice_html(d: &FakturData) -> String {
    let hit = hitung_faktur(&d.items, d.ongkir);
    let mut rows = String::new();
    for (i, r) in hit.rows.iter().enumerate() {
        let diskon = if r.diskon_p > 0.0 {
            format!("{}%", r.diskon_p)
        } else {
            String::new()
        };
        rows.push_str(&format!(
            "<tr><td class=\"c\">{}</td><td>{}</td><td>{}</td><td class=\"c\">{}</td><td class=\"c\">{}</td><td class=\"r\">{}</td><td class=\"r\">{}</td><td class=\"r\">{}</td></tr>",
            i + 1,
            esc(&r.produk),
            esc(&r.sku),
            r.qty,
            esc(&r.satuan),
            format_rp(r.harga),
            esc(&diskon),
            format_rp(r.jumlah as f64),
        ));
    }
    if rows.is_empty() {
        rows.push_str(
            "<tr><td colspan=\"8\" style=\"text-align:center;color:#64748b\">Belum ada item</td></tr>",
        );
    }
    let tanggal = format_ymd_long(&d.fak_tanggal);
    let jatuh_tempo = format_ymd_long(&d.fak_jatuh_tempo);
    let nama_penjual = esc(&d.penjual.nama);
    let alamat_penjual = esc(&d.penjual.alamat);
    let hp_penjual = esc(&sanitize_telp(&d.penjual.hp));
    let npwp = if d.penjual.npwp.trim().is_empty() {
        String::new()
    } else {
        format!(" &middot; NPWP: {}", esc(d.penjual.npwp.trim()))
    };
    let status = if d.fak_status.trim().is_empty() {
        "Terbit"
    } else {
        d.fak_status.trim()
    };
    let catatan = if d.fak_catatan.trim().is_empty() {
        String::new()
    } else {
        format!(
            "<div class=\"catatan\">Catatan: {}</div>",
            esc(&d.fak_catatan)
        )
    };
    let penandatangan = esc(&nama_depan(&d.penjual.nama));
    let pembeli_nama = if d.pembeli.nama.trim().is_empty() {
        "-".to_string()
    } else {
        esc(&d.pembeli.nama)
    };
    let pembeli_alamat = esc(&d.pembeli.alamat);
    let pembeli_hp = esc(&sanitize_telp(&d.pembeli.hp));
    let pembeli_email = if d.pembeli.email.trim().is_empty() {
        String::new()
    } else {
        format!("<p>{}</p>", esc(d.pembeli.email.trim()))
    };

    let style = r#"
@page { size: A4; margin: 0; }
* { box-sizing: border-box; }
body { margin: 0; padding: 32px 36px; font-family: "Inter", Arial, sans-serif; color: #0f172a; font-size: 12px; background: #ffffff; }
.head { display: flex; justify-content: space-between; align-items: flex-start; border-bottom: 3px solid #0f172a; padding-bottom: 14px; gap: 16px; }
.kop-nama { font-size: 20px; font-weight: 800; } .kop-meta { color: #64748b; font-size: 11px; }
.judul { font-size: 24px; font-weight: 800; text-align: right; } .judul-sub { color: #64748b; font-size: 12px; text-align: right; }
.info { display: flex; justify-content: space-between; gap: 20px; margin: 18px 0; }
.blok { width: 50%; } .blok h3 { font-size: 11px; text-transform: uppercase; letter-spacing: .08em; color: #64748b; margin: 0 0 4px; }
.blok p { margin: 0 0 6px; }
table { width: 100%; border-collapse: collapse; }
th { background: #0f172a; color: #ffffff; padding: 6px 8px; font-size: 11px; text-align: left; }
td { padding: 6px 8px; border-bottom: 1px solid #e2e8f0; }
th.c, td.c { text-align: center; } th.r, td.r { text-align: right; }
.ringkas { width: 300px; margin-left: auto; margin-top: 16px; }
.ringkas .row { display: flex; justify-content: space-between; padding: 3px 0; }
.ringkas .total { font-size: 16px; font-weight: 800; border-top: 2px solid #0f172a; margin-top: 4px; padding-top: 8px; }
.catatan { margin-top: 16px; font-size: 11px; color: #64748b; }
.ttd { display: flex; justify-content: space-between; margin-top: 56px; }
.ttd .col { width: 40%; text-align: center; font-size: 11px; } .ttd .sp { height: 40px; }
.ttd-line { border-top: 1px solid #0f172a; margin-bottom: 4px; }
.print-hint { text-align: center; margin: 18px 0 0; }
.print-hint button { padding: 9px 18px; font-weight: 700; cursor: pointer; }
@media print { body { padding: 18px 24px; } .print-hint { display: none !important; } }
"#;

    format!(
        "<!DOCTYPE html><html lang=\"id\"><head><meta charset=\"utf-8\"><title>Faktur {fak_no}</title><style>{style}</style></head><body>\
<div class=\"head\"><div><div class=\"kop-nama\">{nama_penjual}</div>\
<div class=\"kop-meta\">{alamat_penjual}</div>\
<div class=\"kop-meta\">{hp_penjual}{npwp}</div></div>\
<div><div class=\"judul\">FAKTUR PENJUALAN</div><div class=\"judul-sub\">No. {fak_no}</div></div></div>\
<div class=\"info\"><div class=\"blok\"><h3>Kepada / Pembeli</h3>\
<p><b>{pembeli_nama}</b></p><p>{pembeli_alamat}</p><p>{pembeli_hp}</p>{pembeli_email}</div>\
<div class=\"blok\"><h3>Informasi Faktur</h3>\
<p><b>Status:</b> {status}</p><p><b>Tanggal:</b> {tanggal}</p><p><b>Jatuh Tempo:</b> {jatuh_tempo}</p></div></div>\
<table><thead><tr><th class=\"c\">No</th><th>Nama Produk</th><th>SKU</th><th class=\"c\">Qty</th><th class=\"c\">Satuan</th><th class=\"r\">Harga Satuan</th><th class=\"c\">Diskon</th><th class=\"r\">Jumlah</th></tr></thead>\
<tbody>{rows}</tbody></table>\
<div class=\"ringkas\">\
<div class=\"row\"><span>Subtotal</span><span>{subtotal}</span></div>\
<div class=\"row\"><span>Diskon</span><span>{diskon}</span></div>\
<div class=\"row\"><span>PPN ({ppn_persen}%)</span><span>{ppn}</span></div>\
<div class=\"row\"><span>Ongkir</span><span>{ongkir}</span></div>\
<div class=\"row total\"><span>Total</span><span>{total}</span></div></div>\
{catatan}\
<div class=\"ttd\"><div class=\"col\"><div class=\"sp\"></div><div class=\"ttd-line\"></div>Penerima</div>\
<div class=\"col\"><div class=\"sp\"></div><div class=\"ttd-line\"></div>Hormat kami<br>{penandatangan}</div></div>\
<div class=\"print-hint\"><button type=\"button\" onclick=\"window.print()\">Cetak / Simpan PDF</button></div>\
</body></html>",
        fak_no = esc(&d.fak_no),
        ppn_persen = PPN_PERSEN,
        subtotal = format_rp(hit.subtotal as f64),
        diskon = format_rp(hit.diskon_total as f64),
        ppn = format_rp(hit.ppn as f64),
        ongkir = format_rp(hit.ongkir as f64),
        total = format_rp(hit.total as f64),
    )
}

// ---------------------------------------------------------------------------
// API Supabase (baca saja)
// ---------------------------------------------------------------------------

pub async fn fetch_katalog() -> Result<Vec<Produk>, String> {
    let client = http_client()?;
    let url = format!(
        "{}/rest/v1/faktur_produk?select=*&harga=gt.0",
        SUPABASE_URL.trim_end_matches('/')
    );
    let resp = client
        .get(&url)
        .header("apikey", SUPABASE_ANON_KEY)
        .header("Authorization", format!("Bearer {SUPABASE_ANON_KEY}"))
        .header("Accept", "application/json")
        .send()
        .await
        .map_err(|e| friendly_error("Gagal memuat katalog faktur", &e))?;
    let status = resp.status();
    if !status.is_success() {
        return Err(status_error("Gagal memuat katalog faktur", status.as_u16()));
    }
    let text = resp
        .text()
        .await
        .map_err(|e| friendly_error("Gagal memuat katalog faktur", &e))?;
    let value: Value = serde_json::from_str(&text)
        .map_err(|e| format!("Gagal memuat katalog faktur - respons server tidak valid: {e}"))?;
    parse_produk(&value)
}

// ---------------------------------------------------------------------------
// UI
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
enum CatalogLoad {
    Loading,
    Ready,
    Failed(String),
}

#[derive(Clone, Copy)]
struct FakturSignals {
    penjual_nama: Signal<String>,
    penjual_alamat: Signal<String>,
    penjual_hp: Signal<String>,
    penjual_npwp: Signal<String>,
    pembeli_nama: Signal<String>,
    pembeli_alamat: Signal<String>,
    pembeli_hp: Signal<String>,
    pembeli_email: Signal<String>,
    fak_no: Signal<String>,
    fak_status: Signal<String>,
    fak_tanggal: Signal<String>,
    fak_jatuh_tempo: Signal<String>,
    fak_catatan: Signal<String>,
    ongkir: Signal<String>,
    rows: Signal<Vec<ItemDraft>>,
}

impl FakturSignals {
    fn data(&self, catalog: &[Produk]) -> FakturData {
        FakturData {
            penjual: Penjual {
                nama: (self.penjual_nama)(),
                alamat: (self.penjual_alamat)(),
                hp: sanitize_telp(&(self.penjual_hp)()),
                npwp: (self.penjual_npwp)(),
            },
            pembeli: Pembeli {
                nama: (self.pembeli_nama)(),
                alamat: (self.pembeli_alamat)(),
                hp: sanitize_telp(&(self.pembeli_hp)()),
                email: (self.pembeli_email)(),
            },
            fak_no: (self.fak_no)(),
            fak_status: (self.fak_status)(),
            fak_tanggal: (self.fak_tanggal)(),
            fak_jatuh_tempo: (self.fak_jatuh_tempo)(),
            fak_catatan: (self.fak_catatan)(),
            ongkir: parse_angka(&(self.ongkir)()),
            items: collect_items(&(self.rows)(), catalog),
        }
    }

    fn reset_pembeli(mut self) {
        let today = today_wib();
        let key = tanggal_key_wib();
        self.pembeli_nama.set(String::new());
        self.pembeli_alamat.set(String::new());
        self.pembeli_hp.set(String::new());
        self.pembeli_email.set(String::new());
        self.fak_no.set(nomor_faktur_berikutnya(&key));
        self.fak_status.set("Terbit".to_string());
        self.fak_tanggal.set(today.clone());
        self.fak_jatuh_tempo.set(jatuh_tempo_default(&today));
        self.fak_catatan.set(String::new());
        self.ongkir.set(String::new());
        self.rows.set(vec![ItemDraft::baru()]);
    }

    fn reset_semua(mut self) {
        let today = today_wib();
        let key = tanggal_key_wib();
        self.penjual_nama.set(DEFAULT_PENJUAL_NAMA.to_string());
        self.penjual_alamat.set(DEFAULT_PENJUAL_ALAMAT.to_string());
        self.penjual_hp.set(DEFAULT_PENJUAL_HP.to_string());
        self.penjual_npwp.set(String::new());
        self.pembeli_nama.set(String::new());
        self.pembeli_alamat.set(String::new());
        self.pembeli_hp.set(String::new());
        self.pembeli_email.set(String::new());
        self.fak_no.set(nomor_faktur_berikutnya(&key));
        self.fak_status.set("Terbit".to_string());
        self.fak_tanggal.set(today.clone());
        self.fak_jatuh_tempo.set(jatuh_tempo_default(&today));
        self.fak_catatan.set(String::new());
        self.ongkir.set(String::new());
        self.rows.set(vec![ItemDraft::baru()]);
    }
}

fn update_item_row(mut rows: Signal<Vec<ItemDraft>>, idx: usize, f: impl FnOnce(&mut ItemDraft)) {
    let mut list = rows.write();
    if let Some(row) = list.get_mut(idx) {
        f(row);
    }
}

#[component]
pub fn Faktur() -> Element {
    let today = today_wib();
    let tanggal_key = tanggal_key_wib();

    let mut catalog = use_signal(Vec::<Produk>::new);
    let mut load_state = use_signal(|| CatalogLoad::Loading);
    let mut reload = use_signal(|| 0u32);

    let mut fs = FakturSignals {
        penjual_nama: use_signal(|| DEFAULT_PENJUAL_NAMA.to_string()),
        penjual_alamat: use_signal(|| DEFAULT_PENJUAL_ALAMAT.to_string()),
        penjual_hp: use_signal(|| DEFAULT_PENJUAL_HP.to_string()),
        penjual_npwp: use_signal(String::new),
        pembeli_nama: use_signal(String::new),
        pembeli_alamat: use_signal(String::new),
        pembeli_hp: use_signal(String::new),
        pembeli_email: use_signal(String::new),
        fak_no: use_signal(|| nomor_faktur_berikutnya(&tanggal_key)),
        fak_status: use_signal(|| "Terbit".to_string()),
        fak_tanggal: use_signal(|| today.clone()),
        fak_jatuh_tempo: use_signal(|| jatuh_tempo_default(&today)),
        fak_catatan: use_signal(String::new),
        ongkir: use_signal(String::new),
        rows: use_signal(|| vec![ItemDraft::baru()]),
    };

    let mut printing = use_signal(|| false);
    let mut notice = use_signal(|| None::<(bool, String)>);

    use_effect(move || {
        let _ = reload();
        load_state.set(CatalogLoad::Loading);
        spawn(async move {
            match fetch_katalog().await {
                Ok(list) => {
                    catalog.set(list);
                    load_state.set(CatalogLoad::Ready);
                }
                Err(err) => {
                    catalog.set(Vec::new());
                    load_state.set(CatalogLoad::Failed(err));
                }
            }
        });
    });

    let mut do_print = move |_| {
        if printing() {
            return;
        }
        let cat = catalog();
        let d = fs.data(&cat);
        if let Err(err) = validasi_faktur(&d) {
            notice.set(Some((false, err)));
            return;
        }
        printing.set(true);
        let html = build_invoice_html(&d);
        let name = format!("Faktur-{}", d.fak_no.trim());
        match print_html(&name, &html) {
            Ok(path) => notice.set(Some((
                true,
                format!(
                    "Faktur diekspor ke {} dan dibuka di browser. Gunakan tombol Cetak / Simpan PDF di halaman tersebut.",
                    path.display()
                ),
            ))),
            Err(err) => notice.set(Some((false, err))),
        }
        printing.set(false);
    };

    let cat_now = catalog();
    let data = fs.data(&cat_now);
    let hit = hitung_faktur(&data.items, data.ongkir);
    let rows_now = (fs.rows)();
    let preview_empty = data.pembeli.nama.trim().is_empty() && data.items.is_empty();
    let preview_html = if preview_empty {
        String::new()
    } else {
        build_invoice_html(&data)
    };
    let state_now = load_state();
    let notice_now = notice();
    let status_now = (fs.fak_status)();
    let katalog_status: Element = match state_now {
        CatalogLoad::Loading => rsx! {
            div { class: "m-note", "Memuat katalog produk dari Supabase..." }
        },
        CatalogLoad::Failed(msg) => rsx! {
            div { class: "doc-notice err", role: "alert",
                span { "{msg} Katalog kosong; item bisa diisi manual." }
                button { class: "btn btn-secondary btn-sm", r#type: "button",
                    onclick: move |_| reload.set(reload() + 1), "Coba lagi" }
            }
        },
        CatalogLoad::Ready => rsx! {
            div { class: "m-note", "Katalog {cat_now.len()} produk dengan harga termuat." }
        },
    };

    rsx! {
        div { class: "tool-doc",
            div { class: "doc-head",
                p { class: "m-sub",
                    "Pembuat faktur penjualan format A4. Katalog dan harga dibaca dari Supabase (faktur_produk); item bebas tetap bisa diketik manual. Data faktur tidak disimpan ke cloud."
                }
            }

            if let Some((ok, text)) = notice_now {
                div { class: if ok { "doc-notice ok" } else { "doc-notice err" }, role: if ok { "status" } else { "alert" },
                    span { "{text}" }
                    button { class: "btn btn-ghost btn-sm", r#type: "button", onclick: move |_| notice.set(None), "Tutup" }
                }
            }

            datalist { id: "faktur-produk-list",
                for (pidx, p) in cat_now.iter().enumerate() {
                    option { key: "{pidx}", value: "{p.name}", label: "{p.sku}" }
                }
            }

            div { class: "doc-layout",
                div { class: "doc-col",
                    div { class: "card doc-card",
                        h3 { class: "doc-card-title", "Data Penjual" }
                        div { class: "field-row",
                            label { class: "field",
                                span { class: "field-label", "Nama / Perusahaan" }
                                input { class: "input", r#type: "text", value: "{fs.penjual_nama}", placeholder: "Nama penjual",
                                    oninput: move |evt| fs.penjual_nama.set(evt.value()), onkeydown: move |evt| evt.stop_propagation() }
                            }
                            label { class: "field",
                                span { class: "field-label", "No. HP / Telepon" }
                                input { class: "input", r#type: "text", value: "{fs.penjual_hp}", placeholder: "+62 ...",
                                    oninput: move |evt| fs.penjual_hp.set(sanitize_telp(&evt.value())), onkeydown: move |evt| evt.stop_propagation() }
                            }
                        }
                        label { class: "field",
                            span { class: "field-label", "Alamat" }
                            textarea { class: "textarea", value: "{fs.penjual_alamat}", placeholder: "Alamat penjual",
                                oninput: move |evt| fs.penjual_alamat.set(evt.value()), onkeydown: move |evt| evt.stop_propagation() }
                        }
                        label { class: "field",
                            span { class: "field-label", "NPWP (opsional)" }
                            input { class: "input", r#type: "text", value: "{fs.penjual_npwp}", placeholder: "00.000.000.0-000.000",
                                oninput: move |evt| fs.penjual_npwp.set(evt.value()), onkeydown: move |evt| evt.stop_propagation() }
                        }
                    }

                    div { class: "card doc-card",
                        h3 { class: "doc-card-title", "Data Pembeli" }
                        label { class: "field",
                            span { class: "field-label", "Nama / Perusahaan *" }
                            input { class: "input", r#type: "text", value: "{fs.pembeli_nama}", placeholder: "Nama pembeli",
                                oninput: move |evt| fs.pembeli_nama.set(evt.value()), onkeydown: move |evt| evt.stop_propagation() }
                        }
                        label { class: "field",
                            span { class: "field-label", "Alamat" }
                            textarea { class: "textarea", value: "{fs.pembeli_alamat}", placeholder: "Alamat pembeli",
                                oninput: move |evt| fs.pembeli_alamat.set(evt.value()), onkeydown: move |evt| evt.stop_propagation() }
                        }
                        div { class: "field-row",
                            label { class: "field",
                                span { class: "field-label", "No. HP / Telepon" }
                                input { class: "input", r#type: "text", value: "{fs.pembeli_hp}", placeholder: "+62 ...",
                                    oninput: move |evt| fs.pembeli_hp.set(sanitize_telp(&evt.value())), onkeydown: move |evt| evt.stop_propagation() }
                            }
                            label { class: "field",
                                span { class: "field-label", "Email (opsional)" }
                                input { class: "input", r#type: "text", value: "{fs.pembeli_email}", placeholder: "nama@email.com",
                                    oninput: move |evt| fs.pembeli_email.set(evt.value()), onkeydown: move |evt| evt.stop_propagation() }
                            }
                        }
                    }

                    div { class: "card doc-card",
                        h3 { class: "doc-card-title", "Informasi Faktur" }
                        label { class: "field",
                            span { class: "field-label", "No. Faktur (otomatis)" }
                            div { class: "doc-inline",
                                input { class: "input", r#type: "text", value: "{fs.fak_no}", placeholder: "INV-YYYYMMDD-NNNN",
                                    oninput: move |evt| fs.fak_no.set(evt.value()), onkeydown: move |evt| evt.stop_propagation() }
                                button { class: "btn btn-secondary btn-sm", r#type: "button",
                                    onclick: move |_| fs.fak_no.set(nomor_faktur_berikutnya(&tanggal_key_wib())),
                                    "Auto" }
                            }
                        }
                        div { class: "field-row",
                            label { class: "field",
                                span { class: "field-label", "Status" }
                                select { class: "select", value: "{status_now}", onchange: move |evt| fs.fak_status.set(evt.value()),
                                    option { value: "Terbit", "Terbit" }
                                    option { value: "Dibayar", "Dibayar" }
                                }
                            }
                            label { class: "field",
                                span { class: "field-label", "Tanggal" }
                                input { class: "input", r#type: "date", value: "{fs.fak_tanggal}",
                                    oninput: move |evt| fs.fak_tanggal.set(evt.value()), onkeydown: move |evt| evt.stop_propagation() }
                            }
                        }
                        div { class: "field-row",
                            label { class: "field",
                                span { class: "field-label", "Jatuh Tempo (opsional)" }
                                input { class: "input", r#type: "date", value: "{fs.fak_jatuh_tempo}",
                                    oninput: move |evt| fs.fak_jatuh_tempo.set(evt.value()), onkeydown: move |evt| evt.stop_propagation() }
                            }
                            label { class: "field",
                                span { class: "field-label", "Ongkir" }
                                input { class: "input", r#type: "number", value: "{fs.ongkir}", placeholder: "0", min: "0", step: "1000",
                                    oninput: move |evt| fs.ongkir.set(evt.value()), onkeydown: move |evt| evt.stop_propagation() }
                            }
                        }
                        label { class: "field",
                            span { class: "field-label", "Catatan (opsional)" }
                            textarea { class: "textarea", value: "{fs.fak_catatan}", placeholder: "Catatan untuk pembeli",
                                oninput: move |evt| fs.fak_catatan.set(evt.value()), onkeydown: move |evt| evt.stop_propagation() }
                        }
                    }

                    div { class: "card doc-card",
                        h3 { class: "doc-card-title", "Item Produk" }
                        {katalog_status}
                        div { class: "table-wrap",
                            table { class: "faktur-item-table",
                                thead {
                                    tr {
                                        th { "Produk" }
                                        th { class: "num", "Qty" }
                                        th { "Satuan" }
                                        th { class: "num", "Harga" }
                                        th { class: "num", "Diskon %" }
                                        th { class: "num", "Jumlah" }
                                        th { "" }
                                    }
                                }
                                tbody {
                                    for (idx, row) in rows_now.iter().enumerate() {
                                        {
                                            let jumlah = jumlah_baris(parse_angka(&row.qty), parse_angka(&row.harga), parse_angka(&row.diskon));
                                            let diskon_str = row.diskon.clone();
                                            let qty_str = row.qty.clone();
                                            let harga_str = row.harga.clone();
                                            let produk_str = row.produk.clone();
                                            let satuan_str = row.satuan.clone();
                                            rsx! {
                                                tr { key: "{idx}",
                                                    td {
                                                        input { class: "input", r#type: "text", list: "faktur-produk-list", value: "{produk_str}",
                                                            placeholder: "Pilih / ketik produk",
                                                            oninput: move |evt| {
                                                                let value = evt.value();
                                                                let matched = cari_produk(&catalog(), &value).cloned();
                                                                update_item_row(fs.rows, idx, |r| {
                                                                    r.produk = value;
                                                                    if let Some(p) = matched {
                                                                        if p.harga() > 0.0 {
                                                                            r.harga = format_harga_input(p.harga());
                                                                            r.diskon = format_diskon_input(diskon_persen(p.harga(), p.harga_asli()));
                                                                        } else {
                                                                            r.harga = String::new();
                                                                            r.diskon = "0".to_string();
                                                                        }
                                                                    } else {
                                                                        r.diskon = "0".to_string();
                                                                    }
                                                                });
                                                            },
                                                            onkeydown: move |evt| evt.stop_propagation() }
                                                    }
                                                    td {
                                                        input { class: "input", r#type: "number", min: "1", step: "1", value: "{qty_str}",
                                                            oninput: move |evt| update_item_row(fs.rows, idx, |r| r.qty = evt.value()),
                                                            onkeydown: move |evt| evt.stop_propagation() }
                                                    }
                                                    td {
                                                        input { class: "input", r#type: "text", value: "{satuan_str}",
                                                            oninput: move |evt| update_item_row(fs.rows, idx, |r| r.satuan = evt.value()),
                                                            onkeydown: move |evt| evt.stop_propagation() }
                                                    }
                                                    td {
                                                        input { class: "input", r#type: "number", min: "0", step: "500", value: "{harga_str}",
                                                            oninput: move |evt| update_item_row(fs.rows, idx, |r| r.harga = evt.value()),
                                                            onkeydown: move |evt| evt.stop_propagation() }
                                                    }
                                                    td {
                                                        input { class: "input", r#type: "number", min: "0", max: "100", step: "0.1", value: "{diskon_str}",
                                                            oninput: move |evt| update_item_row(fs.rows, idx, |r| r.diskon = evt.value()),
                                                            onkeydown: move |evt| evt.stop_propagation() }
                                                    }
                                                    td { class: "num faktur-jumlah", "{format_rp(jumlah as f64)}" }
                                                    td {
                                                        button { class: "btn btn-ghost btn-sm", r#type: "button",
                                                            onclick: move |_| { fs.rows.write().remove(idx); },
                                                            "Hapus" }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        button { class: "btn btn-secondary btn-sm", r#type: "button",
                            onclick: move |_| fs.rows.write().push(ItemDraft::baru()),
                            "+ Tambah Produk" }

                        div { class: "doc-summary",
                            div { class: "doc-summary-row", span { "Subtotal" } span { "{format_rp(hit.subtotal as f64)}" } }
                            div { class: "doc-summary-row", span { "Diskon" } span { "{format_rp(hit.diskon_total as f64)}" } }
                            div { class: "doc-summary-row", span { "PPN ({PPN_PERSEN:.0}%)" } span { "{format_rp(hit.ppn as f64)}" } }
                            div { class: "doc-summary-row", span { "Ongkir" } span { "{format_rp(hit.ongkir as f64)}" } }
                            div { class: "doc-summary-row total", span { "Total" } span { "{format_rp(hit.total as f64)}" } }
                        }
                    }
                }

                div { class: "doc-col doc-preview-col",
                    div { class: "card doc-card",
                        h3 { class: "doc-card-title", "Preview & Aksi" }
                        div { class: "doc-actions",
                            button { class: "btn btn-primary", r#type: "button", disabled: printing(), onclick: move |_| do_print(()),
                                if printing() { "Menyiapkan..." } else { "Simpan PDF / Cetak" }
                            }
                            button { class: "btn btn-secondary", r#type: "button", onclick: move |_| fs.reset_pembeli(), "Faktur Baru" }
                            button { class: "btn btn-ghost", r#type: "button", onclick: move |_| fs.reset_semua(), "Bersihkan" }
                        }
                        if preview_empty {
                            div { class: "state-panel", "Isi data pembeli dan tambah produk untuk melihat preview faktur." }
                        } else {
                            iframe { class: "doc-preview", title: "Preview faktur", srcdoc: "{preview_html}" }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::date::format_long_id;
    use chrono::NaiveDate;

    fn item(produk: &str, qty: f64, harga: f64, diskon: f64) -> FakturItem {
        FakturItem {
            produk: produk.to_string(),
            sku: "SKU-1".to_string(),
            qty,
            satuan: "pcs".to_string(),
            harga,
            diskon,
        }
    }

    #[test]
    fn hitung_faktur_qty_harga_diskon_dan_ppn() {
        // 10 * 100.000 * (1 - 10%) = 900.000; 2 * 50.000 = 100.000 -> subtotal 1.000.000
        // PPN 11% = 110.000; ongkir 25.000 -> total 1.135.000
        let items = vec![item("A", 10.0, 100_000.0, 10.0), item("B", 2.0, 50_000.0, 0.0)];
        let hit = hitung_faktur(&items, 25_000.0);
        assert_eq!(hit.rows[0].jumlah, 900_000);
        assert_eq!(hit.rows[1].jumlah, 100_000);
        assert_eq!(hit.subtotal, 1_000_000);
        assert_eq!(hit.diskon_total, 100_000);
        assert_eq!(hit.ppn, 110_000);
        assert_eq!(hit.ongkir, 25_000);
        assert_eq!(hit.total, 1_135_000);
    }

    #[test]
    fn hitung_faktur_rounds_ppn_and_clamps_invalid_inputs() {
        // subtotal 1.234.567 -> PPN 135.802,37 -> 135.802
        let hit = hitung_faktur(&[item("A", 1.0, 1_234_567.0, 0.0)], 0.0);
        assert_eq!(hit.ppn, 135_802);
        assert_eq!(hit.total, 1_370_369);

        // ongkir negatif -> 0; qty negatif -> 0; diskon >100 -> 100; harga negatif -> 0
        let invalid = vec![
            item("Neg", -2.0, 100_000.0, 0.0),
            item("Diskon", 3.0, 100_000.0, 150.0),
            item("Harga", 2.0, -50_000.0, 0.0),
        ];
        let hit2 = hitung_faktur(&invalid, -50_000.0);
        assert_eq!(hit2.rows[0].qty, 0);
        assert_eq!(hit2.rows[0].jumlah, 0);
        assert_eq!(hit2.rows[1].diskon_p, 100.0);
        assert_eq!(hit2.rows[1].jumlah, 0);
        assert_eq!(hit2.rows[2].harga, 0.0);
        assert_eq!(hit2.rows[2].jumlah, 0);
        assert_eq!(hit2.ongkir, 0);
        assert_eq!(hit2.subtotal, 0);
        assert_eq!(hit2.ppn, 0);
        assert_eq!(hit2.total, 0);
    }

    #[test]
    fn hitung_faktur_handles_nan_and_non_finite_inputs() {
        let items = vec![
            FakturItem { produk: "X".into(), sku: String::new(), qty: f64::NAN, satuan: String::new(), harga: 1000.0, diskon: 0.0 },
            FakturItem { produk: "Y".into(), sku: String::new(), qty: 1.0, satuan: " ".into(), harga: f64::INFINITY, diskon: f64::NAN },
        ];
        let hit = hitung_faktur(&items, f64::NAN);
        assert_eq!(hit.rows[0].qty, 0);
        assert_eq!(hit.rows[0].satuan, "pcs");
        assert_eq!(hit.rows[1].harga, 0.0);
        assert_eq!(hit.rows[1].diskon_p, 0.0);
        assert_eq!(hit.ongkir, 0);
        assert_eq!(hit.total, 0);
    }

    #[test]
    fn diskon_persen_matches_web_examples() {
        // 195.000 -> 185.000 = 5.1%; 235.000 -> 200.000 = 14.9%
        assert_eq!(diskon_persen(185_000.0, 195_000.0), 5.1);
        assert_eq!(diskon_persen(200_000.0, 235_000.0), 14.9);
        assert_eq!(diskon_persen(0.0, 100_000.0), 0.0);
        assert_eq!(diskon_persen(200_000.0, 200_000.0), 0.0);
        assert_eq!(diskon_persen(200_000.0, 100_000.0), 0.0);
    }

    #[test]
    fn sanitize_telp_keeps_digits_and_leading_plus() {
        assert_eq!(sanitize_telp("+62 813-2856-7221"), "+6281328567221");
        assert_eq!(sanitize_telp("0812-3456-7890"), "081234567890");
        assert_eq!(sanitize_telp("+62+813"), "+62813");
        assert_eq!(sanitize_telp("abc"), "");
    }

    #[test]
    fn formatting_rupiah_and_diskon() {
        assert_eq!(format_rp(0.0), "Rp 0");
        assert_eq!(format_rp(1_500_000.0), "Rp 1.500.000");
        assert_eq!(format_rp(1234.6), "Rp 1.235");
        assert_eq!(format_rp(-2500.0), "-Rp 2.500");
        assert_eq!(format_diskon_input(5.1), "5.1");
        assert_eq!(format_diskon_input(14.9), "14.9");
        assert_eq!(format_diskon_input(10.0), "10");
        assert_eq!(format_harga_input(185_000.0), "185000");
    }

    #[test]
    fn validation_requires_nomor_pembeli_items_and_prices() {
        let mut d = FakturData {
            penjual: Penjual {
                nama: "Supersub".into(),
                ..Default::default()
            },
            pembeli: Pembeli {
                nama: "Budi".into(),
                ..Default::default()
            },
            fak_no: "INV-20261230-0001".into(),
            fak_status: "Terbit".into(),
            items: vec![item("A", 1.0, 100_000.0, 0.0)],
            ..Default::default()
        };
        assert!(validasi_faktur(&d).is_ok());

        d.pembeli.nama = "  ".into();
        assert!(validasi_faktur(&d).unwrap_err().contains("pembeli"));
        d.pembeli.nama = "Budi".into();

        d.items.clear();
        assert!(validasi_faktur(&d).unwrap_err().contains("minimal 1 produk"));
        d.items = vec![item("A", 1.0, 0.0, 0.0)];
        assert!(validasi_faktur(&d).unwrap_err().contains("belum diisi harga"));

        d.items = vec![item("A", 1.0, 1000.0, 0.0)];
        d.fak_no = "INV-2026-01".into();
        assert!(validasi_faktur(&d).unwrap_err().contains("Format nomor faktur"));
        assert!(valid_nomor_faktur("INV-20261230-0001"));
        assert!(valid_nomor_faktur("INV-20261230-12"));
        assert!(!valid_nomor_faktur("INV-20261230-"));
        assert!(!valid_nomor_faktur("INV-2026123-0001"));
    }

    #[test]
    fn collect_items_skips_empty_and_derives_sku_from_catalog() {
        let catalog = vec![Produk {
            name: "Waterproof Hitam".into(),
            sku: "SWP Hitam".into(),
            harga: Some(200_000.0),
            harga_asli: Some(235_000.0),
        }];
        let rows = vec![
            ItemDraft::baru(),
            ItemDraft {
                produk: "Waterproof Hitam".into(),
                qty: "2".into(),
                satuan: " ".into(),
                harga: "200000".into(),
                diskon: "14.9".into(),
            },
            ItemDraft {
                produk: "Produk Bebas".into(),
                qty: "0".into(),
                satuan: "unit".into(),
                harga: "5000".into(),
                diskon: "0".into(),
            },
        ];
        let items = collect_items(&rows, &catalog);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].sku, "SWP Hitam");
        assert_eq!(items[0].satuan, "pcs");
        assert_eq!(items[0].diskon, 14.9);
    }

    #[test]
    fn nomor_faktur_and_jatuh_tempo_helpers() {
        assert_eq!(format_nomor_faktur("20261230", 1), "INV-20261230-0001");
        assert_eq!(format_nomor_faktur("20261230", 12345), "INV-20261230-12345");
        assert_eq!(jatuh_tempo_default("2026-12-30"), "2027-01-13");
        assert_eq!(jatuh_tempo_default(""), "");
        assert_eq!(
            format_ymd_long("2026-08-17"),
            format_long_id(NaiveDate::from_ymd_opt(2026, 8, 17).expect("tanggal valid"))
        );
    }

    #[test]
    fn invoice_html_escapes_user_text_and_lists_totals() {
        let d = FakturData {
            penjual: Penjual {
                nama: "Supersub <Admin>".into(),
                alamat: "Jl. A & \"B\"".into(),
                hp: "+62 813-2856-7221".into(),
                npwp: String::new(),
            },
            pembeli: Pembeli {
                nama: "<script>alert(1)</script>".into(),
                alamat: "Alamat <b>tebal</b>".into(),
                hp: "0812".into(),
                email: "budi@example.com <x>".into(),
            },
            fak_no: "INV-20261230-0001".into(),
            fak_status: "Dibayar".into(),
            fak_tanggal: "2026-12-30".into(),
            fak_jatuh_tempo: "2027-01-13".into(),
            fak_catatan: "Catatan <img src=x onerror=alert(1)>".into(),
            ongkir: 10_000.0,
            items: vec![FakturItem {
                produk: "Item <A> & \"B\"".into(),
                sku: "SKU<1>".into(),
                qty: 2.0,
                satuan: "pcs".into(),
                harga: 100_000.0,
                diskon: 10.0,
            }],
        };
        let html = build_invoice_html(&d);
        assert!(!html.contains("<script>alert(1)</script>"));
        assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
        assert!(!html.contains("<img src=x"));
        assert!(html.contains("Item &lt;A&gt; &amp; &quot;B&quot;"));
        assert!(html.contains("SKU&lt;1&gt;"));
        assert!(html.contains("Supersub &lt;Admin&gt;"));
        assert!(html.contains("budi@example.com &lt;x&gt;"));
        assert!(html.contains("30 Desember 2026"));
        assert!(html.contains("13 Januari 2027"));
        assert!(html.contains("Dibayar"));
        // 2 * 100.000 * 90% = 180.000; PPN 19.800; ongkir 10.000; total 209.800
        assert!(html.contains("Rp 180.000"));
        assert!(html.contains("Rp 19.800"));
        assert!(html.contains("Rp 209.800"));
        assert!(html.contains("PPN (11%)"));
        assert!(html.contains("10%"));
    }

    #[test]
    fn parse_produk_reads_rows_and_rejects_non_array() {
        let value = serde_json::json!([
            {"sku": "SWP Hitam", "name": "Waterproof Hitam", "harga": 200000, "harga_asli": 235000},
            {"sku": "X", "name": "", "harga": null}
        ]);
        let rows = parse_produk(&value).expect("katalog valid");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].harga(), 200_000.0);
        assert_eq!(rows[0].harga_asli(), 235_000.0);
        assert!(parse_produk(&serde_json::json!({"error": "x"})).is_err());
    }
}
