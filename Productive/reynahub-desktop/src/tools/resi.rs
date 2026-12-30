use std::sync::OnceLock;

use chrono::NaiveDate;
use dioxus::prelude::*;
use serde::Deserialize;

use crate::core::date::{format_long_id, now_wib, parse_ymd, today_wib};
use crate::core::print::{escape_html, print_html};

const EMBEDDED_PRODUK_JSON: &str = include_str!("../../../resi-generator/products.json");

pub const DEFAULT_PENGIRIM_NAMA: &str = "Supersub";
pub const DEFAULT_PENGIRIM_HP: &str = "+62 813-2856-7221";
pub const DEFAULT_PENGIRIM_ALAMAT: &str = "Jl. Jatihandap No.108, Jatihandap, Kec. Mandalajati, Kota Bandung, Jawa Barat 40193, Indonesia";

pub const EXPEDITIONS: [(&str, &str); 6] = [
    ("JNE", "JNE"),
    ("POS", "POS"),
    ("JNT", "J&T"),
    ("JNT CARGO", "JNT Cargo"),
    ("BARAKA EXPRESS", "Baraka"),
    ("OJOL", "Ojol"),
];

pub const LAYANAN: [(&str, &str); 5] = [
    ("Reguler", "Reguler"),
    ("Instant", "Instant"),
    ("Next Day", "Next Day"),
    ("Cargo", "Cargo"),
    ("Economy", "Eco"),
];

// ---------------------------------------------------------------------------
// Logika murni (diuji unit test)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Product {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub sku: String,
}

pub fn parse_products(json: &str) -> Result<Vec<Product>, String> {
    let rows: Vec<Product> = serde_json::from_str(json)
        .map_err(|e| format!("Katalog produk resi tidak valid: {e}"))?;
    Ok(rows
        .into_iter()
        .filter(|p| !p.name.trim().is_empty())
        .collect())
}

pub fn catalog_produk() -> &'static [Product] {
    static CATALOG: OnceLock<Vec<Product>> = OnceLock::new();
    CATALOG
        .get_or_init(|| parse_products(EMBEDDED_PRODUK_JSON).unwrap_or_default())
        .as_slice()
}

pub fn cari_produk<'a>(catalog: &'a [Product], query: &str) -> Option<&'a Product> {
    let q = query.trim();
    if q.is_empty() {
        return None;
    }
    catalog
        .iter()
        .find(|p| p.name.eq_ignore_ascii_case(q) || p.sku.eq_ignore_ascii_case(q))
}

pub fn filter_produk<'a>(catalog: &'a [Product], query: &str, limit: usize) -> Vec<&'a Product> {
    let q = query.trim().to_lowercase();
    if q.is_empty() || limit == 0 {
        return Vec::new();
    }
    catalog
        .iter()
        .filter(|p| {
            p.name.to_lowercase().contains(&q) || p.sku.to_lowercase().contains(&q)
        })
        .take(limit)
        .collect()
}

/// Hanya angka, `+`, dan `-` (sama seperti `validatePhone` web).
pub fn sanitize_phone(raw: &str) -> String {
    raw.chars()
        .filter(|c| c.is_ascii_digit() || *c == '+' || *c == '-')
        .collect()
}

pub fn label_ekspedisi(value: &str) -> &str {
    EXPEDITIONS
        .iter()
        .find(|(v, _)| *v == value)
        .map(|(_, label)| *label)
        .unwrap_or(value)
}

pub fn label_layanan(value: &str) -> &str {
    LAYANAN
        .iter()
        .find(|(v, _)| *v == value)
        .map(|(_, label)| *label)
        .unwrap_or(value)
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProductDraft {
    pub nama: String,
    pub sku: String,
    pub qty: String,
}

impl ProductDraft {
    pub fn baru() -> Self {
        Self {
            nama: String::new(),
            sku: String::new(),
            qty: "1".to_string(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProductRow {
    pub nama: String,
    pub sku: String,
    pub qty: i64,
}

pub fn parse_qty_resi(raw: &str) -> i64 {
    let value = raw.trim().parse::<f64>().ok().filter(|v| v.is_finite());
    match value {
        Some(v) if v.floor() as i64 >= 1 => v.floor() as i64,
        _ => 1,
    }
}

pub fn collect_products(rows: &[ProductDraft]) -> Vec<ProductRow> {
    let mut out = Vec::new();
    for row in rows {
        let nama = row.nama.trim().to_string();
        if nama.is_empty() {
            continue;
        }
        out.push(ProductRow {
            nama,
            sku: row.sku.trim().to_string(),
            qty: parse_qty_resi(&row.qty),
        });
    }
    out
}

pub fn total_qty(rows: &[ProductRow]) -> i64 {
    rows.iter().map(|r| r.qty).sum()
}

/// Lembar pertama 7 baris produk, lembar lanjutan 15 baris (sama seperti web).
pub fn split_pages(products: &[ProductRow]) -> Vec<Vec<ProductRow>> {
    if products.is_empty() {
        return vec![Vec::new()];
    }
    let mut pages = Vec::new();
    let mut idx = 0usize;
    let mut first = true;
    while idx < products.len() {
        let size = if first { 7 } else { 15 };
        first = false;
        let end = (idx + size).min(products.len());
        pages.push(products[idx..end].to_vec());
        idx = end;
    }
    pages
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ResiData {
    pub ekspedisi: String,
    pub layanan: String,
    pub sender_mode: String,
    pub nama_pengirim: String,
    pub no_hp_pengirim: String,
    pub alamat_pengirim: String,
    pub nama_penerima: String,
    pub no_hp_penerima: String,
    pub alamat_penerima: String,
    pub berat: String,
    pub catatan: String,
    pub produk: Vec<ProductRow>,
}

pub fn validasi_resi(d: &ResiData) -> Result<(), String> {
    if d.sender_mode == "reseller" {
        if d.nama_pengirim.trim().is_empty() {
            return Err("Nama pengirim wajib diisi.".to_string());
        }
        if d.alamat_pengirim.trim().is_empty() {
            return Err("Alamat pengirim wajib diisi.".to_string());
        }
    }
    if d.nama_penerima.trim().is_empty() {
        return Err("Nama penerima wajib diisi.".to_string());
    }
    if d.alamat_penerima.trim().is_empty() {
        return Err("Alamat penerima wajib diisi.".to_string());
    }
    if d.produk.is_empty() {
        return Err("Tambahkan minimal 1 produk.".to_string());
    }
    Ok(())
}

fn esc(s: &str) -> String {
    escape_html(s)
}

fn esc_br(s: &str) -> String {
    escape_html(s).replace("\r\n", "\n").replace('\n', "<br>")
}

fn rows_html(products: &[ProductRow]) -> String {
    if products.is_empty() {
        return "<tr><td colspan=\"3\" style=\"text-align:center;color:#999999;padding:6px;border-bottom:1px solid #000\">-</td></tr>".to_string();
    }
    let mut out = String::new();
    for p in products {
        out.push_str(&format!(
            "<tr><td style=\"padding:6px 8px;font-size:11px;border-bottom:1px solid #000\">{}</td><td style=\"padding:6px 8px;font-size:10px;text-align:center;border-bottom:1px solid #000\">{}</td><td style=\"padding:6px 8px;font-size:11px;font-weight:700;text-align:center;border-bottom:1px solid #000\">{}</td></tr>",
            esc(&p.nama),
            if p.sku.trim().is_empty() { "-".to_string() } else { esc(&p.sku) },
            p.qty,
        ));
    }
    out
}

fn product_section(rows: &str, caption: Option<&str>) -> String {
    let cap = caption
        .map(|c| format!("<div class=\"lbl\">{}</div>", esc(c)))
        .unwrap_or_default();
    format!(
        "<div class=\"sec flow\">{cap}<table><thead><tr><th>Nama Produk</th><th style=\"text-align:center\">SKU</th><th style=\"text-align:center\">Qty</th></tr></thead><tbody>{rows}</tbody></table></div>"
    )
}

/// Tanggal panjang Indonesia untuk label resi.
pub fn format_tanggal_resi(tanggal: NaiveDate) -> String {
    format_long_id(tanggal)
}

pub fn build_resi_html(d: &ResiData, tanggal: NaiveDate) -> String {
    let tgl = format_tanggal_resi(tanggal);
    let logo_section = if d.sender_mode == "reseller" {
        "<svg class=\"hdr-ico\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"#000\" stroke-width=\"1.8\" stroke-linecap=\"round\" stroke-linejoin=\"round\" role=\"img\" aria-label=\"Paket\"><path d=\"M21 8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16Z\"/><path d=\"m3.3 7 8.7 5 8.7-5\"/><path d=\"M12 22V12\"/><path d=\"m7.5 4.27 9 5.15\"/></svg>"
    } else {
        "<div style=\"font-size:16px;font-weight:900;color:#000;letter-spacing:1px\">SUPERSUB</div>"
    };
    let exp_name = esc(label_ekspedisi(&d.ekspedisi));
    let exp_logo = format!(
        "<div style=\"font-size:15px;font-weight:900;text-align:right\">{exp_name}</div>"
    );

    let top_html = format!(
        "<div class=\"hdr\"><div class=\"hdr-left\">{logo_section}</div><div class=\"hdr-center\"><span class=\"layanan-txt\">{}</span></div><div class=\"hdr-right\">{exp_logo}</div></div>\
<div class=\"sec\"><div class=\"lbl\">Pengirim</div><div class=\"vb\">{}</div><div class=\"vn\">{}</div><div class=\"vn\">Telp: {}</div></div>\
<div class=\"sec alt\"><div class=\"lbl\">Penerima</div><div class=\"vb\" style=\"font-size:20px;line-height:1.15\">{}</div><div class=\"vn\" style=\"font-size:12px\">{}</div><div class=\"vb\">Telp: {}</div></div>\
<div class=\"row2\"><div class=\"c1\"><div class=\"lbl\">Tanggal</div><div class=\"vb\" style=\"font-size:11px\">{}</div></div><div class=\"c2\"><div class=\"lbl\">Berat</div><div class=\"vb\">{}</div></div></div>",
        esc(&d.layanan),
        if d.nama_pengirim.trim().is_empty() { "-".to_string() } else { esc(&d.nama_pengirim) },
        if d.alamat_pengirim.trim().is_empty() { "-".to_string() } else { esc(&d.alamat_pengirim) },
        if d.no_hp_pengirim.trim().is_empty() { "-".to_string() } else { esc(&d.no_hp_pengirim) },
        if d.nama_penerima.trim().is_empty() { "-".to_string() } else { esc(&d.nama_penerima) },
        if d.alamat_penerima.trim().is_empty() { "-".to_string() } else { esc(&d.alamat_penerima) },
        if d.no_hp_penerima.trim().is_empty() { "-".to_string() } else { esc(&d.no_hp_penerima) },
        esc(&tgl),
        if d.berat.trim().is_empty() { "-".to_string() } else { esc(&d.berat) },
    );

    let catatan_section = if d.catatan.trim().is_empty() {
        String::new()
    } else {
        format!(
            "<div class=\"sec\"><div class=\"lbl\">Catatan</div><div style=\"border:1px dashed #000;border-radius:4px;padding:5px 8px;font-size:10px;line-height:1.4\">{}</div></div>",
            esc_br(&d.catatan)
        )
    };
    let footer_html = format!(
        "<div class=\"ftr-print\">SUPERSUB &bull; Terima Kasih Telah Berbelanja! &bull; {}</div>",
        esc(&tgl)
    );

    let pages = split_pages(&d.produk);
    let mut pages_html = String::new();
    for (i, chunk) in pages.iter().enumerate() {
        let is_first = i == 0;
        let rows = rows_html(chunk);
        let body = if is_first {
            format!(
                "{}{}{}",
                top_html,
                product_section(&rows, None),
                catatan_section
            )
        } else {
            product_section(&rows, Some("Lanjutan Produk"))
        };
        pages_html.push_str(&format!(
            "<div class=\"page\"><div class=\"page-body\">{body}</div>{footer_html}</div>"
        ));
    }

    let style_css = r#"
* { margin:0; padding:0; box-sizing:border-box; }
body { font-family: Arial, sans-serif; background: #ECEDEF; width: 100mm; color:#000; }
.pages { -webkit-mask: radial-gradient(circle 7px at 50% 0, #0000 98%, #000) 0 0 / 14px 100% repeat-x; mask: radial-gradient(circle 7px at 50% 0, #0000 98%, #000) 0 0 / 14px 100% repeat-x; }
.page { position: relative; width: 100mm; height: 150mm; background:#fff; box-shadow:0 2px 12px rgba(0,0,0,.12); margin: 0 auto 10px; }
.page-body { width: 100mm; height: 143mm; overflow: hidden; }
.hdr { background: #fff; border-bottom: 2px solid #000; display:grid; grid-template-columns:1fr auto 1fr; align-items:center; padding:10px 12px; gap:10px; }
.hdr-left { justify-self:start; min-width:0; }
.hdr-center { justify-self:center; text-align:center; min-width:0; }
.hdr-right { justify-self:end; min-width:0; }
.layanan-txt { font-size:14px; font-weight:800; text-transform:uppercase; letter-spacing:.5px; color:#000; overflow-wrap:anywhere; }
.exp-logo { max-height:35px; max-width:110px; object-fit:contain; display:block; }
.hdr-ico { width:30px; height:30px; display:block; }
.sec { padding:8px 12px; border:1px solid #000; border-radius:4px; margin:5px 8px; background:#fff; break-inside:avoid; }
.sec.flow { break-inside:auto; }
.sec.alt { background:#f9f9f9; }
.lbl { font-size:8px; font-weight:bold; text-transform:uppercase; color:#000; margin-bottom:2px; }
.vb { font-size:13px; font-weight:700; color:#000; line-height:1.2; overflow-wrap:anywhere; word-break:break-word; }
.vn { font-size:11px; color:#000; line-height:1.4; overflow-wrap:anywhere; word-break:break-word; }
.row2 { display:flex; margin:5px 8px; border:1px solid #000; border-radius:4px; overflow:hidden; break-inside:avoid; }
.c1 { flex:1; padding:7px 12px; border-right:1px solid #000; min-width:0; }
.c2 { flex:1; padding:7px 12px; min-width:0; }
table { width:100%; border-collapse: separate; border-spacing: 0; margin-top:5px; table-layout:fixed; }
th { border-top:1px solid #000; border-bottom:1px solid #000; background:#eee; font-size:9px; font-weight:700; padding:6px 8px; text-align:left; }
th:nth-child(1), td:nth-child(1) { width:auto; }
th:nth-child(2), td:nth-child(2) { width:34%; text-align:center; }
th:nth-child(3), td:nth-child(3) { width:34px; text-align:center; }
td { overflow-wrap:anywhere; word-break:break-word; }
tbody tr { break-inside:avoid; }
.ftr-print { position:absolute; left:0; right:0; bottom:0; text-align:center; font-size:9px; font-weight:700; color:#000; border-top:2px solid #000; padding:4px 0; background:#fff; }
.print-hint { text-align:center; padding:12px 20px 24px; }
.print-hint button { padding:10px 20px; font-weight:bold; cursor:pointer; }
@page { size: 100mm 150mm; margin: 0; }
@media print { body{background:#fff !important; width:100mm} .page{box-shadow:none !important; margin:0} .pages{ -webkit-mask:none !important; mask:none !important } .print-hint { display:none !important; } .sec, .row2, tbody tr { break-inside:avoid; } }
"#;

    format!(
        "<!DOCTYPE html><html lang=\"id\"><head><meta charset=\"UTF-8\"><title>Resi {}</title><style>{style_css}</style></head><body><div class=\"pages\">{pages_html}</div><div class=\"print-hint\"><button type=\"button\" onclick=\"window.print()\">Cetak Resi</button></div></body></html>",
        esc(label_ekspedisi(&d.ekspedisi))
    )
}

// ---------------------------------------------------------------------------
// UI
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct ResiSignals {
    ekspedisi: Signal<String>,
    layanan: Signal<String>,
    sender_mode: Signal<String>,
    reseller_nama: Signal<String>,
    reseller_hp: Signal<String>,
    reseller_alamat: Signal<String>,
    penerima_nama: Signal<String>,
    penerima_hp: Signal<String>,
    penerima_alamat: Signal<String>,
    berat: Signal<String>,
    catatan: Signal<String>,
    rows: Signal<Vec<ProductDraft>>,
}

impl ResiSignals {
    fn data(&self) -> ResiData {
        let (nama_pengirim, no_hp_pengirim, alamat_pengirim) = if (self.sender_mode)() == "reseller" {
            (
                (self.reseller_nama)(),
                sanitize_phone(&(self.reseller_hp)()),
                (self.reseller_alamat)(),
            )
        } else {
            (
                DEFAULT_PENGIRIM_NAMA.to_string(),
                DEFAULT_PENGIRIM_HP.to_string(),
                DEFAULT_PENGIRIM_ALAMAT.to_string(),
            )
        };
        ResiData {
            ekspedisi: (self.ekspedisi)(),
            layanan: (self.layanan)(),
            sender_mode: (self.sender_mode)(),
            nama_pengirim,
            no_hp_pengirim,
            alamat_pengirim,
            nama_penerima: (self.penerima_nama)(),
            no_hp_penerima: sanitize_phone(&(self.penerima_hp)()),
            alamat_penerima: (self.penerima_alamat)(),
            berat: (self.berat)(),
            catatan: (self.catatan)(),
            produk: collect_products(&(self.rows)()),
        }
    }

    fn reset(mut self) {
        self.ekspedisi.set("JNE".to_string());
        self.layanan.set("Reguler".to_string());
        self.sender_mode.set("default".to_string());
        self.reseller_nama.set(String::new());
        self.reseller_hp.set(String::new());
        self.reseller_alamat.set(String::new());
        self.penerima_nama.set(String::new());
        self.penerima_hp.set(String::new());
        self.penerima_alamat.set(String::new());
        self.berat.set(String::new());
        self.catatan.set(String::new());
        self.rows.set(vec![ProductDraft::baru()]);
    }
}

fn update_produk_row(
    mut rows: Signal<Vec<ProductDraft>>,
    idx: usize,
    f: impl FnOnce(&mut ProductDraft),
) {
    let mut list = rows.write();
    if let Some(row) = list.get_mut(idx) {
        f(row);
    }
}

#[component]
pub fn Resi() -> Element {
    let mut rs = ResiSignals {
        ekspedisi: use_signal(|| "JNE".to_string()),
        layanan: use_signal(|| "Reguler".to_string()),
        sender_mode: use_signal(|| "default".to_string()),
        reseller_nama: use_signal(String::new),
        reseller_hp: use_signal(String::new),
        reseller_alamat: use_signal(String::new),
        penerima_nama: use_signal(String::new),
        penerima_hp: use_signal(String::new),
        penerima_alamat: use_signal(String::new),
        berat: use_signal(String::new),
        catatan: use_signal(String::new),
        rows: use_signal(|| vec![ProductDraft::baru()]),
    };
    let mut printing = use_signal(|| false);
    let mut notice = use_signal(|| None::<(bool, String)>);

    let today_raw = today_wib();
    let today = parse_ymd(&today_raw).unwrap_or_else(|| now_wib().date_naive());

    let mut do_print = move |_| {
        if printing() {
            return;
        }
        let d = rs.data();
        if let Err(err) = validasi_resi(&d) {
            notice.set(Some((false, err)));
            return;
        }
        printing.set(true);
        let html = build_resi_html(&d, today);
        let name = format!("Resi-{}-{}", d.ekspedisi, today.format("%Y%m%d"));
        match print_html(&name, &html) {
            Ok(path) => notice.set(Some((
                true,
                format!(
                    "Label resi diekspor ke {} dan dibuka di browser. Gunakan tombol Cetak Resi atau Ctrl+P.",
                    path.display()
                ),
            ))),
            Err(err) => notice.set(Some((false, err))),
        }
        printing.set(false);
    };

    let data = rs.data();
    let rows_now = (rs.rows)();
    let eksp_now = (rs.ekspedisi)();
    let layanan_now = (rs.layanan)();
    let mode_now = (rs.sender_mode)();
    let preview_empty = data.nama_penerima.trim().is_empty() && data.produk.is_empty();
    let preview_html = if preview_empty {
        String::new()
    } else {
        build_resi_html(&data, today)
    };
    let notice_now = notice();
    let total = total_qty(&data.produk);

    rsx! {
        div { class: "tool-doc",
            div { class: "doc-head",
                p { class: "m-sub",
                    "Generator label resi cetak 100 x 150 mm. Katalog produk tertanam dari products.json Resi Generator. Data form tidak disimpan ke server."
                }
            }

            if let Some((ok, text)) = notice_now {
                div { class: if ok { "doc-notice ok" } else { "doc-notice err" }, role: if ok { "status" } else { "alert" },
                    span { "{text}" }
                    button { class: "btn btn-ghost btn-sm", r#type: "button", onclick: move |_| notice.set(None), "Tutup" }
                }
            }

            datalist { id: "resi-produk-list",
                for (i, p) in catalog_produk().iter().enumerate() {
                    option { key: "{i}", value: "{p.name}", label: "{p.sku}" }
                }
            }

            div { class: "doc-layout",
                div { class: "doc-col",
                    div { class: "card doc-card",
                        h3 { class: "doc-card-title", "Ekspedisi & Layanan" }
                        div { class: "chip-row",
                            for (value, label) in EXPEDITIONS {
                                button {
                                    key: "{value}",
                                    class: if eksp_now == value { "chip active" } else { "chip" },
                                    r#type: "button",
                                    onclick: move |_| rs.ekspedisi.set(value.to_string()),
                                    "{label}"
                                }
                            }
                        }
                        div { class: "chip-row doc-chip-gap",
                            for (value, label) in LAYANAN {
                                button {
                                    key: "{value}",
                                    class: if layanan_now == value { "chip active" } else { "chip" },
                                    r#type: "button",
                                    onclick: move |_| rs.layanan.set(value.to_string()),
                                    "{label}"
                                }
                            }
                        }
                    }

                    div { class: "card doc-card",
                        h3 { class: "doc-card-title", "Info Pengirim" }
                        div { class: "chip-row",
                            button { class: if mode_now == "default" { "chip active" } else { "chip" }, r#type: "button",
                                onclick: move |_| rs.sender_mode.set("default".to_string()), "TRK Supersub (Default)" }
                            button { class: if mode_now == "reseller" { "chip active" } else { "chip" }, r#type: "button",
                                onclick: move |_| rs.sender_mode.set("reseller".to_string()), "RDLS Reseller" }
                        }
                        if mode_now == "default" {
                            div { class: "doc-locked-group",
                                div { class: "doc-locked-tag", "Data pengirim terkunci - Supersub" }
                                div { class: "field", span { class: "field-label", "Nama Pengirim" }, div { class: "doc-locked", "{DEFAULT_PENGIRIM_NAMA}" } }
                                div { class: "field", span { class: "field-label", "No. HP" }, div { class: "doc-locked", "{DEFAULT_PENGIRIM_HP}" } }
                                div { class: "field", span { class: "field-label", "Alamat" }, div { class: "doc-locked doc-locked-area", "{DEFAULT_PENGIRIM_ALAMAT}" } }
                            }
                        } else {
                            label { class: "field", span { class: "field-label", "Nama Pengirim *" }
                                input { class: "input", r#type: "text", value: "{rs.reseller_nama}", placeholder: "Nama pengirim / toko reseller",
                                    oninput: move |evt| rs.reseller_nama.set(evt.value()), onkeydown: move |evt| evt.stop_propagation() }
                            }
                            label { class: "field", span { class: "field-label", "No. HP Pengirim" }
                                input { class: "input", r#type: "tel", value: "{rs.reseller_hp}", placeholder: "+62xxx",
                                    oninput: move |evt| rs.reseller_hp.set(sanitize_phone(&evt.value())), onkeydown: move |evt| evt.stop_propagation() }
                            }
                            label { class: "field", span { class: "field-label", "Alamat Pengirim *" }
                                textarea { class: "textarea", value: "{rs.reseller_alamat}", placeholder: "Jl. ... Kec. ... Kab. ...",
                                    oninput: move |evt| rs.reseller_alamat.set(evt.value()), onkeydown: move |evt| evt.stop_propagation() }
                            }
                        }
                    }

                    div { class: "card doc-card",
                        h3 { class: "doc-card-title", "Info Penerima" }
                        label { class: "field", span { class: "field-label", "Nama Penerima *" }
                            input { class: "input", r#type: "text", value: "{rs.penerima_nama}", placeholder: "Nama lengkap penerima",
                                oninput: move |evt| rs.penerima_nama.set(evt.value()), onkeydown: move |evt| evt.stop_propagation() }
                        }
                        div { class: "field-row",
                            label { class: "field", span { class: "field-label", "No. HP Penerima" }
                                input { class: "input", r#type: "tel", value: "{rs.penerima_hp}", placeholder: "+62xxx",
                                    oninput: move |evt| rs.penerima_hp.set(sanitize_phone(&evt.value())), onkeydown: move |evt| evt.stop_propagation() }
                            }
                            label { class: "field", span { class: "field-label", "Berat (Kg)" }
                                input { class: "input", r#type: "number", min: "0.1", step: "0.1", value: "{rs.berat}", placeholder: "0.5",
                                    oninput: move |evt| rs.berat.set(evt.value()), onkeydown: move |evt| evt.stop_propagation() }
                            }
                        }
                        label { class: "field", span { class: "field-label", "Alamat Penerima *" }
                            textarea { class: "textarea", value: "{rs.penerima_alamat}", placeholder: "Jl. ... Kec. ... Kab. ... Provinsi ...",
                                oninput: move |evt| rs.penerima_alamat.set(evt.value()), onkeydown: move |evt| evt.stop_propagation() }
                        }
                    }

                    div { class: "card doc-card",
                        h3 { class: "doc-card-title", "Detail Produk" }
                        div { class: "resi-produk-head",
                            span { class: "field-label", "Nama Produk (cari dari katalog)" }
                            span { class: "field-label", "SKU / Varian" }
                            span { class: "field-label", "Qty" }
                            span { }
                        }
                        for (idx, row) in rows_now.iter().enumerate() {
                            {
                                let nama_val = row.nama.clone();
                                let sku_val = row.sku.clone();
                                let qty_val = row.qty.clone();
                                rsx! {
                                    div { key: "{idx}", class: "resi-produk-row",
                                        input { class: "input", r#type: "text", list: "resi-produk-list", value: "{nama_val}",
                                            placeholder: "Cari nama produk...",
                                            oninput: move |evt| {
                                                let value = evt.value();
                                                let matched = cari_produk(catalog_produk(), &value).cloned();
                                                update_produk_row(rs.rows, idx, |r| {
                                                    r.nama = value;
                                                    if let Some(p) = matched {
                                                        r.sku = p.sku;
                                                    }
                                                });
                                            },
                                            onkeydown: move |evt| evt.stop_propagation() }
                                        input { class: "input", r#type: "text", value: "{sku_val}", placeholder: "SKU / varian",
                                            oninput: move |evt| update_produk_row(rs.rows, idx, |r| r.sku = evt.value()),
                                            onkeydown: move |evt| evt.stop_propagation() }
                                        input { class: "input", r#type: "number", min: "1", value: "{qty_val}",
                                            oninput: move |evt| update_produk_row(rs.rows, idx, |r| r.qty = evt.value()),
                                            onkeydown: move |evt| evt.stop_propagation() }
                                        button { class: "btn btn-ghost btn-sm", r#type: "button",
                                            onclick: move |_| {
                                                let jumlah_baris = rs.rows.read().len();
                                                if jumlah_baris > 1 {
                                                    rs.rows.write().remove(idx);
                                                } else {
                                                    notice.set(Some((false, "Minimal 1 produk.".to_string())));
                                                }
                                            },
                                            "Hapus" }
                                    }
                                }
                            }
                        }
                        button { class: "btn btn-secondary btn-sm", r#type: "button",
                            onclick: move |_| rs.rows.write().push(ProductDraft::baru()),
                            "+ Tambah Produk" }
                        div { class: "m-note", "{data.produk.len()} baris produk, total qty {total}." }
                    }

                    div { class: "card doc-card",
                        h3 { class: "doc-card-title", "Catatan Tambahan" }
                        textarea { class: "textarea", value: "{rs.catatan}", placeholder: "Contoh: Fragile - jangan ditumpuk. COD Rp 50.000",
                            oninput: move |evt| rs.catatan.set(evt.value()), onkeydown: move |evt| evt.stop_propagation() }
                    }
                }

                div { class: "doc-col doc-preview-col",
                    div { class: "card doc-card",
                        h3 { class: "doc-card-title", "Preview & Cetak" }
                        div { class: "doc-actions",
                            button { class: "btn btn-primary", r#type: "button", disabled: printing(), onclick: move |_| do_print(()),
                                if printing() { "Menyiapkan..." } else { "Preview & Cetak" }
                            }
                            button { class: "btn btn-secondary", r#type: "button", onclick: move |_| rs.reset(), "Reset" }
                        }
                        if preview_empty {
                            div { class: "state-panel", "Isi nama penerima atau produk untuk melihat preview resi." }
                        } else {
                            iframe { class: "doc-preview resi-preview", title: "Preview resi", srcdoc: "{preview_html}" }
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

    fn sample_data() -> ResiData {
        ResiData {
            ekspedisi: "JNE".into(),
            layanan: "Reguler".into(),
            sender_mode: "default".into(),
            nama_pengirim: DEFAULT_PENGIRIM_NAMA.into(),
            no_hp_pengirim: DEFAULT_PENGIRIM_HP.into(),
            alamat_pengirim: DEFAULT_PENGIRIM_ALAMAT.into(),
            nama_penerima: "Budi".into(),
            no_hp_penerima: "0812-3456".into(),
            alamat_penerima: "Bandung".into(),
            berat: "0.5".into(),
            catatan: String::new(),
            produk: vec![ProductRow {
                nama: "Waterproof Hitam".into(),
                sku: "SWP Hitam".into(),
                qty: 2,
            }],
        }
    }

    #[test]
    fn embedded_catalog_parses_all_products() {
        let rows = parse_products(EMBEDDED_PRODUK_JSON).expect("products.json valid");
        assert_eq!(rows.len(), 390);
        assert_eq!(rows[0].name, "Waterproof Hitam");
        assert_eq!(rows[0].sku, "SWP Hitam");
        assert_eq!(catalog_produk().len(), 390);
        assert!(parse_products("bukan json").is_err());
    }

    #[test]
    fn catalog_lookup_and_filter_work() {
        let cat = catalog_produk();
        assert_eq!(cari_produk(cat, "waterproof hitam").map(|p| p.sku.as_str()), Some("SWP Hitam"));
        assert_eq!(cari_produk(cat, "swp putih").map(|p| p.name.as_str()), Some("Waterproof Putih"));
        assert!(cari_produk(cat, "tidak-ada").is_none());
        let found = filter_produk(cat, "Aerogrip", 3);
        assert_eq!(found.len(), 3);
        assert!(found.iter().all(|p| p.name.starts_with("Aerogrip")));
        assert!(filter_produk(cat, "", 10).is_empty());
    }

    #[test]
    fn sanitize_phone_keeps_digits_plus_minus() {
        assert_eq!(sanitize_phone("+62 813-2856-7221"), "+62813-2856-7221");
        assert_eq!(sanitize_phone("0812 abc 3456"), "08123456");
        assert_eq!(sanitize_phone("(021) 555"), "021555");
        assert_eq!(sanitize_phone(""), "");
    }

    #[test]
    fn product_rows_parse_qty_and_total() {
        let rows = vec![
            ProductDraft { nama: "A".into(), sku: "S1".into(), qty: "2".into() },
            ProductDraft { nama: "B".into(), sku: "".into(), qty: "abc".into() },
            ProductDraft { nama: "C".into(), sku: "S3".into(), qty: "0".into() },
            ProductDraft { nama: "  ".into(), sku: "X".into(), qty: "5".into() },
        ];
        let produk = collect_products(&rows);
        assert_eq!(produk.len(), 3);
        assert_eq!(produk[0].qty, 2);
        assert_eq!(produk[1].qty, 1);
        assert_eq!(produk[2].qty, 1);
        assert_eq!(total_qty(&produk), 4);
        assert_eq!(parse_qty_resi("3.9"), 3);
    }

    #[test]
    fn validation_checks_required_fields() {
        let mut d = sample_data();
        assert!(validasi_resi(&d).is_ok());

        d.nama_penerima = " ".into();
        assert_eq!(validasi_resi(&d).unwrap_err(), "Nama penerima wajib diisi.");
        d.nama_penerima = "Budi".into();

        d.alamat_penerima = String::new();
        assert_eq!(validasi_resi(&d).unwrap_err(), "Alamat penerima wajib diisi.");
        d.alamat_penerima = "Bandung".into();

        d.produk.clear();
        assert_eq!(validasi_resi(&d).unwrap_err(), "Tambahkan minimal 1 produk.");
        d.produk = sample_data().produk;

        d.sender_mode = "reseller".into();
        d.nama_pengirim = String::new();
        assert_eq!(validasi_resi(&d).unwrap_err(), "Nama pengirim wajib diisi.");
        d.nama_pengirim = "Toko".into();
        d.alamat_pengirim = String::new();
        assert_eq!(validasi_resi(&d).unwrap_err(), "Alamat pengirim wajib diisi.");
    }

    #[test]
    fn page_splitting_uses_7_then_15_rows() {
        let make = |n: usize| -> Vec<ProductRow> {
            (0..n)
                .map(|i| ProductRow { nama: format!("P{i}"), sku: "S".into(), qty: 1 })
                .collect()
        };
        assert_eq!(split_pages(&[]).len(), 1);
        assert_eq!(split_pages(&make(7)).len(), 1);
        assert_eq!(split_pages(&make(7))[0].len(), 7);
        let p8 = split_pages(&make(8));
        assert_eq!(p8.len(), 2);
        assert_eq!(p8[0].len(), 7);
        assert_eq!(p8[1].len(), 1);
        let p22 = split_pages(&make(22));
        assert_eq!(p22.len(), 2);
        assert_eq!(p22[1].len(), 15);
        assert_eq!(p22.iter().map(|p| p.len()).sum::<usize>(), 22);
        let p23 = split_pages(&make(23));
        assert_eq!(p23.len(), 3);
        assert_eq!(p23[2].len(), 1);
    }

    #[test]
    fn resi_html_escapes_text_and_renders_pages() {
        let mut d = sample_data();
        d.nama_penerima = "<script>alert(1)</script>".into();
        d.alamat_penerima = "Jl. <b>A</b> & \"C\"".into();
        d.catatan = "Baris 1\n<img src=x onerror=alert(1)>".into();
        d.produk[0].nama = "Produk <A>".into();
        d.produk[0].sku = "SKU \"1\"".into();
        let tanggal = NaiveDate::from_ymd_opt(2026, 12, 30).expect("tanggal valid");
        let html = build_resi_html(&d, tanggal);
        assert!(!html.contains("<script>alert(1)</script>"));
        assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
        assert!(!html.contains("<img src=x"));
        assert!(html.contains("Produk &lt;A&gt;"));
        assert!(html.contains("SKU &quot;1&quot;"));
        assert!(html.contains("Jl. &lt;b&gt;A&lt;/b&gt; &amp; &quot;C&quot;"));
        assert!(html.contains("30 Desember 2026"));
        assert!(html.contains("JNE"));
        assert!(html.contains("width: 100mm"));
        assert!(html.contains("height: 150mm"));
        assert!(html.contains("SUPERSUB"));
        assert!(html.contains("Catatan"));
    }

    #[test]
    fn resi_html_without_products_and_multiple_pages() {
        let mut d = sample_data();
        d.produk.clear();
        let tanggal = NaiveDate::from_ymd_opt(2026, 1, 5).expect("tanggal valid");
        let empty_html = build_resi_html(&d, tanggal);
        assert_eq!(empty_html.matches("class=\"page\"").count(), 1);
        assert!(empty_html.contains(">5 Januari 2026<"));
        assert!(empty_html.contains("<td colspan=\"3\""));

        d.produk = (0..16)
            .map(|i| ProductRow { nama: format!("P{i}"), sku: "S".into(), qty: 1 })
            .collect();
        d.sender_mode = "reseller".into();
        let multi = build_resi_html(&d, tanggal);
        assert_eq!(multi.matches("class=\"page\"").count(), 2);
        assert!(multi.contains("Lanjutan Produk"));
        assert!(!multi.contains(">SUPERSUB<"));
    }
}
