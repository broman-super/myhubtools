use dioxus::prelude::*;

use crate::core::date::{format_ymd_long, today_wib};
use crate::core::print::{escape_html, print_html};
use crate::tools::faktur::format_int_dots;

pub const MARGIN_MURABAHAH: f64 = 0.08;
pub const MAKS_TENOR_QARDH: i64 = 3;
pub const MAKS_TENOR_MURABAHAH: i64 = 6;
pub const MENGETAHUI_DEFAULT: &str = "R.M TAQWA";
pub const MENYETUJUI_DEFAULT: &str = "SALSA MEIDA H.P";

// ---------------------------------------------------------------------------
// Logika murni (diuji unit test)
// ---------------------------------------------------------------------------

pub fn parse_rupiah(raw: &str) -> f64 {
    let digits: String = raw.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        return 0.0;
    }
    digits
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .unwrap_or(0.0)
}

/// Format input angka dengan pemisah ribuan titik (hanya digit).
pub fn format_rupiah_input(raw: &str) -> String {
    let digits: String = raw.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        return String::new();
    }
    let trimmed = digits.trim_start_matches('0');
    let normalized = if trimmed.is_empty() { "0" } else { trimmed };
    let value: i64 = normalized.parse::<i64>().unwrap_or(i64::MAX);
    format_int_dots(value)
}

pub fn format_ribuan(v: f64) -> String {
    if !v.is_finite() {
        return "0".to_string();
    }
    format_int_dots(v.round() as i64)
}

pub fn format_rupiah_dak(v: f64) -> String {
    format!("Rp {}", format_ribuan(v))
}

/// Format nomor telepon Indonesia `08XX-XXXX-XXXX`, hanya digit, maks 13 digit.
pub fn format_phone_dak(raw: &str) -> String {
    let digits: String = raw
        .chars()
        .filter(|c| c.is_ascii_digit())
        .take(13)
        .collect();
    if digits.len() <= 4 {
        return digits;
    }
    let mut out = String::new();
    out.push_str(&digits[..4]);
    if digits.len() > 4 {
        out.push('-');
        let end = digits.len().min(8);
        out.push_str(&digits[4..end]);
    }
    if digits.len() > 8 {
        out.push('-');
        out.push_str(&digits[8..]);
    }
    out
}

pub fn parse_tenor(raw: &str) -> i64 {
    raw.trim().parse::<f64>().ok().filter(|v| v.is_finite()).unwrap_or(0.0).trunc() as i64
}

#[derive(Clone, Debug, PartialEq)]
pub struct QardhCalc {
    pub nominal: f64,
    pub tenor: i64,
    pub cicilan: f64,
}

pub fn hitung_qardh(nominal: f64, tenor: f64) -> QardhCalc {
    let nom = if nominal.is_finite() && nominal > 0.0 {
        nominal
    } else {
        0.0
    };
    let t = if tenor.is_finite() { tenor.trunc() as i64 } else { 0 };
    let tenor_eff = if t < 1 {
        1
    } else if t > MAKS_TENOR_QARDH {
        MAKS_TENOR_QARDH
    } else {
        t
    };
    QardhCalc {
        nominal: nom,
        tenor: tenor_eff,
        cicilan: if nom > 0.0 { nom / tenor_eff as f64 } else { 0.0 },
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MurabahahCalc {
    pub harga: f64,
    pub margin: f64,
    pub total: f64,
    pub tenor: i64,
    pub cicilan: f64,
}

pub fn hitung_murabahah(harga: f64, tenor: f64) -> MurabahahCalc {
    let harga_ok = if harga.is_finite() && harga > 0.0 {
        harga
    } else {
        0.0
    };
    let t = if tenor.is_finite() { tenor.trunc() as i64 } else { 0 };
    let tenor_eff = if t < 1 {
        1
    } else if t > MAKS_TENOR_MURABAHAH {
        MAKS_TENOR_MURABAHAH
    } else {
        t
    };
    let margin = harga_ok * MARGIN_MURABAHAH;
    let total = harga_ok + margin;
    MurabahahCalc {
        harga: harga_ok,
        margin,
        total,
        tenor: tenor_eff,
        cicilan: if harga_ok > 0.0 {
            total / tenor_eff as f64
        } else {
            0.0
        },
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DakData {
    pub nama: String,
    pub entitas: String,
    pub jabatan: String,
    pub telp: String,
    pub alamat: String,
    pub jenis: String,
    pub nominal_qardh: String,
    pub tenor_qardh: String,
    pub nama_barang: String,
    pub spesifikasi: String,
    pub harga_barang: String,
    pub tenor_barang: String,
    pub rasio: String,
    pub rekomendasi: String,
    pub catatan_verifikasi: String,
    pub tanggal: String,
    pub ttd_nama: String,
    pub mengetahui: String,
    pub menyetujui: String,
}

pub fn validasi_dak(d: &DakData) -> Result<(), String> {
    if d.nama.trim().is_empty()
        || d.entitas.trim().is_empty()
        || d.jabatan.trim().is_empty()
        || d.telp.trim().is_empty()
        || d.alamat.trim().is_empty()
    {
        return Err("Mohon lengkapi seluruh Data Diri Pemohon (BAB I) terlebih dahulu.".to_string());
    }
    if d.tanggal.trim().is_empty() {
        return Err("Mohon isi Tanggal Pengajuan terlebih dahulu.".to_string());
    }
    if d.jenis == "qardh" {
        if !(parse_rupiah(&d.nominal_qardh) > 0.0) {
            return Err("Nominal pengajuan Qardh wajib diisi dan lebih dari 0.".to_string());
        }
        let tenor = parse_tenor(&d.tenor_qardh);
        if !(1..=MAKS_TENOR_QARDH).contains(&tenor) {
            return Err("Tenor Qardh harus antara 1 sampai 3 bulan.".to_string());
        }
        return Ok(());
    }
    if d.jenis == "murabahah" {
        if d.nama_barang.trim().is_empty() || d.spesifikasi.trim().is_empty() {
            return Err(
                "Mohon lengkapi Rincian Pengajuan Pembiayaan Barang (Murabahah) terlebih dahulu."
                    .to_string(),
            );
        }
        if !(parse_rupiah(&d.harga_barang) > 0.0) {
            return Err("Harga barang wajib diisi dan lebih dari 0.".to_string());
        }
        let tenor = parse_tenor(&d.tenor_barang);
        if !(1..=MAKS_TENOR_MURABAHAH).contains(&tenor) {
            return Err("Tenor Murabahah harus antara 1 sampai 6 bulan.".to_string());
        }
        return Ok(());
    }
    Err("Pilih jenis pengajuan terlebih dahulu.".to_string())
}

fn esc(s: &str) -> String {
    escape_html(s)
}

fn checked(active: bool) -> &'static str {
    if active {
        "[x]"
    } else {
        "[ ]"
    }
}

fn esc_multiline(s: &str) -> String {
    escape_html(s).replace("\r\n", "\n").replace('\n', "<br>")
}

fn display_ttd(raw: &str, fallback: &str) -> String {
    let value = raw.trim();
    let text = if value.is_empty() { fallback } else { value };
    esc(&text.to_uppercase())
}

pub fn build_dak_html(d: &DakData) -> String {
    let is_qardh = d.jenis == "qardh";
    let is_murabahah = d.jenis == "murabahah";

    let nominal_qardh = parse_rupiah(&d.nominal_qardh);
    let qardh = hitung_qardh(nominal_qardh, parse_tenor(&d.tenor_qardh) as f64);
    let q_nominal = if is_qardh && nominal_qardh > 0.0 {
        format_int_dots(nominal_qardh.round() as i64)
    } else {
        String::new()
    };
    let q_cicilan = if is_qardh && nominal_qardh > 0.0 {
        format_ribuan(qardh.cicilan)
    } else {
        String::new()
    };
    let q_tenor = if is_qardh { esc(d.tenor_qardh.trim()) } else { String::new() };

    let harga = parse_rupiah(&d.harga_barang);
    let murabahah = hitung_murabahah(harga, parse_tenor(&d.tenor_barang) as f64);
    let m_harga = if is_murabahah && harga > 0.0 {
        format_int_dots(harga.round() as i64)
    } else {
        String::new()
    };
    let m_margin = if is_murabahah && harga > 0.0 {
        format_ribuan(murabahah.margin)
    } else {
        String::new()
    };
    let m_total = if is_murabahah && harga > 0.0 {
        format_ribuan(murabahah.total)
    } else {
        String::new()
    };
    let m_cicilan = if is_murabahah && harga > 0.0 {
        format_ribuan(murabahah.cicilan)
    } else {
        String::new()
    };
    let m_tenor = if is_murabahah {
        esc(d.tenor_barang.trim())
    } else {
        String::new()
    };

    let tanggal = {
        let long = format_ymd_long(&d.tanggal);
        if long.is_empty() {
            esc(&d.tanggal)
        } else {
            esc(&long)
        }
    };
    let pemohon = display_ttd(&d.ttd_nama, "......................");
    let mengetahui = display_ttd(&d.mengetahui, MENGETAHUI_DEFAULT);
    let menyetujui = display_ttd(&d.menyetujui, MENYETUJUI_DEFAULT);

    let style = r#"
@page { size: A4; margin: 2cm; }
* { box-sizing: border-box; }
body { font-family: "Inter", Arial, sans-serif; font-size: 11pt; line-height: 1.5; background: #e2e8f0; color: #0f172a; margin: 0; padding: 20px; }
.document-page { background: #ffffff; width: 21cm; min-height: 29.7cm; padding: 2cm; box-shadow: 0 10px 30px rgba(0,0,0,.2); margin: 0 auto; }
.doc-title { text-align: center; font-weight: bold; font-size: 12pt; margin: 0; }
.doc-subtitle { text-align: center; font-weight: bold; font-size: 12pt; margin: 0 0 20px 0; }
.section-title { font-weight: bold; margin: 15px 0 5px 0; font-size: 11pt; }
table { width: 100%; border-collapse: collapse; margin-bottom: 10px; }
td { border: 1px solid #0f172a; padding: 4px 8px; vertical-align: middle; }
.no-border-table td { border: none; padding: 2px 5px; vertical-align: top; }
.indent-text { padding-left: 20px; font-size: 10.5pt; }
.money { display: flex; gap: 4px; align-items: center; }
.money .prefix { flex: 0 0 auto; }
.money .value { flex: 1; min-height: 1.2em; }
.print-actions { text-align: center; margin: 0 0 14px; }
.print-actions button { padding: 8px 16px; background: #1e3a8a; color: #ffffff; border: none; border-radius: 6px; cursor: pointer; font-size: 10.5pt; font-weight: bold; }
.ttd-cell { text-align: center; }
.ttd-space { height: 60px; }
.ttd-name { text-transform: uppercase; }
.keterangan { font-size: 9pt; }
@media print {
  body { background: #ffffff; padding: 0; }
  .document-page { box-shadow: none; padding: 0; width: 100%; min-height: auto; margin: 0; }
  .print-actions { display: none !important; }
  table, tr, td { page-break-inside: avoid; break-inside: avoid; }
  h3, .section-title, .doc-title { page-break-after: avoid; break-after: avoid; }
  .no-border-table { page-break-inside: avoid; break-inside: avoid; }
}
"#;

    let qardh_rows = format!(
        "<tr><td width=\"50%\">Nominal yang Diajukan</td><td><div class=\"money\"><span class=\"prefix\">Rp.</span><span class=\"value\">{q_nominal}</span></div></td></tr>\
<tr><td>Tenor/Jangka Waktu Cicilan (Bulan)</td><td><div class=\"money\"><span class=\"value\">{q_tenor}</span><span>Bulan</span><span class=\"keterangan\">(Maks 3 Bulan)</span></div></td></tr>\
<tr><td>Estimasi Cicilan per Bulan<br><span class=\"keterangan\">(Wajib maksimal 20% dari gaji bersih bulanan)</span></td><td><div class=\"money\"><span class=\"prefix\">Rp.</span><span class=\"value\">{q_cicilan}</span></div></td></tr>"
    );

    let murabahah_rows = format!(
        "<tr><td width=\"30%\">Nama Barang</td><td>{}</td></tr>\
<tr><td>Spesifikasi</td><td>{}</td></tr>\
<tr><td>Harga Barang</td><td><div class=\"money\"><span class=\"prefix\">Rp.</span><span class=\"value\">{m_harga}</span></div></td></tr>\
<tr><td>Margin 8%</td><td><div class=\"money\"><span class=\"prefix\">Rp.</span><span class=\"value\">{m_margin}</span></div></td></tr>\
<tr><td>Total Pembiayaan</td><td><div class=\"money\"><span class=\"prefix\">Rp.</span><span class=\"value\">{m_total}</span></div></td></tr>\
<tr><td>Tenor/Jangka Waktu Cicilan</td><td><div class=\"money\"><span class=\"value\">{m_tenor}</span><span>Bulan</span><span class=\"keterangan\">(Maks 6 Bulan)</span></div></td></tr>\
<tr><td>Estimasi Cicilan per Bulan<br><span class=\"keterangan\">(Wajib maksimal 20% dari gaji bersih bulanan)</span></td><td><div class=\"money\"><span class=\"prefix\">Rp.</span><span class=\"value\">{m_cicilan}</span></div></td></tr>",
        if is_murabahah { esc_multiline(&d.nama_barang) } else { String::new() },
        if is_murabahah { esc_multiline(&d.spesifikasi) } else { String::new() },
    );

    let verif_rasio_aman = checked(d.rasio == "Aman");
    let verif_rasio_tidak = checked(d.rasio == "Tidak Aman");
    let rekom_setuju = checked(d.rekomendasi == "Disetujui");
    let rekom_tolak = checked(d.rekomendasi == "Ditolak");
    let rekom_tunda = checked(d.rekomendasi == "Ditunda");

    format!(
        "<!DOCTYPE html><html lang=\"id\"><head><meta charset=\"UTF-8\"><title>Formulir Dana Amanah Karyawan</title><style>{style}</style></head><body>\
<div class=\"print-actions\"><button type=\"button\" onclick=\"window.print()\">Cetak / Simpan PDF</button></div>\
<div class=\"document-page\">\
<div class=\"doc-title\">FORMULIR PENGAJUAN DANA AMANAH KARYAWAN</div>\
<div class=\"doc-subtitle\">PT. ELFIQA KARYA TRIANGGA</div>\
<div class=\"section-title\">I. DATA DIRI PEMOHON</div>\
<table>\
<tr><td width=\"30%\">Nama Lengkap</td><td>{nama}</td></tr>\
<tr><td>Entitas</td><td>{entitas}</td></tr>\
<tr><td>Jabatan</td><td>{jabatan}</td></tr>\
<tr><td>No. Telp</td><td>{telp}</td></tr>\
<tr><td>Alamat</td><td>{alamat}</td></tr>\
</table>\
<div class=\"section-title\">II. JENIS PENGAJUAN BANTUAN</div>\
<div style=\"margin-bottom:5px\">Pilih salah satu sesuai jalur yang tersedia:</div>\
<div class=\"indent-text\">{q_cek} <b>Dana Darurat (Qardh)</b></div>\
<div class=\"indent-text\">Tujuan: Sakit, musibah, pendidikan anak, atau kebutuhan pokok mendesak.</div>\
<div class=\"indent-text\">Ketentuan: Nominal pengembalian sama dengan pinjaman (Tanpa Margin).</div>\
<div class=\"indent-text\" style=\"margin-top:6px\">{m_cek} <b>Pembiayaan Barang (Murabahah)</b></div>\
<div class=\"indent-text\">Tujuan: Pembelian HP kerja, laptop, alat produktif, atau kebutuhan rumah tangga.</div>\
<div class=\"indent-text\">Ketentuan: Akad jual beli dengan margin yang disepakati.</div>\
<div class=\"section-title\">III. RINCIAN PENGAJUAN &amp; KEMAMPUAN CICILAN</div>\
<div style=\"font-style:italic;margin-bottom:5px\">Pengisian disesuaikan dengan jenis pengajuan sebelumnya.</div>\
<div><b>Dana Darurat (Qardh)</b></div>\
<table>{qardh_rows}</table>\
<div><b>Pembiayaan Barang (Murabahah)</b></div>\
<table>{murabahah_rows}</table>\
<div class=\"section-title\">IV. PERNYATAAN KOMITMEN &amp; AKAD AMANAH</div>\
<div>Dengan mengisi formulir ini, saya menyatakan bahwa:</div>\
<ul style=\"margin:0;padding-left:20px\">\
<li>Informasi yang saya berikan adalah benar dan digunakan untuk kebutuhan yang mendesak, bukan untuk gaya hidup atau kegiatan konsumtif yang tidak wajar.</li>\
<li>Saya saat ini tidak memiliki pinjaman aktif lainnya dalam program Dana Amanah yang belum lunas.</li>\
<li>Saya bersedia melakukan pembayaran melalui sistem pemotongan gaji secara otomatis setiap bulan sampai kewajiban lunas.</li>\
<li>Saya memahami bahwa pengajuan ini dapat disetujui, ditunda, atau ditolak berdasarkan kondisi dana dan hasil verifikasi kemampuan bayar.</li>\
</ul>\
<div><b>Prinsip Utama: Amanah, Adil, Tertib, Syariah, dan Tidak Memberatkan.</b></div>\
<div class=\"section-title\">V. BAGIAN VERIFIKASI (DIISI OLEH PENGELOLA)</div>\
<table>\
<tr><td width=\"40%\">Rasio Cicilan (Maks 20% Gaji)</td><td>{rasio_aman} Aman &nbsp;&nbsp;|&nbsp;&nbsp; {rasio_tidak} Tidak Aman</td></tr>\
<tr><td>Rekomendasi Pengelola</td><td>{rekom_setuju} Disetujui &nbsp;&nbsp;|&nbsp;&nbsp; {rekom_tolak} Ditolak &nbsp;&nbsp;|&nbsp;&nbsp; {rekom_tunda} Ditunda</td></tr>\
<tr><td>Catatan</td><td>{catatan}</td></tr>\
</table>\
<div style=\"margin-top:15px\">Tanggal Pengajuan, {tanggal}</div>\
<table class=\"no-border-table\" style=\"margin-top:20px;text-align:center;width:100%\">\
<tr>\
<td width=\"33%\" class=\"ttd-cell\"><div>Pemohon,</div><div class=\"ttd-space\"></div><div>( <span class=\"ttd-name\">{pemohon}</span> )</div><div class=\"keterangan\">&nbsp;</div></td>\
<td width=\"33%\" class=\"ttd-cell\"><div>Mengetahui,</div><div class=\"ttd-space\"></div><div>( <span class=\"ttd-name\">{mengetahui}</span> )</div><div class=\"keterangan\">HR - GA</div></td>\
<td width=\"33%\" class=\"ttd-cell\"><div>Menyetujui,</div><div class=\"ttd-space\"></div><div>( <span class=\"ttd-name\">{menyetujui}</span> )</div><div class=\"keterangan\">Accounting</div></td>\
</tr></table>\
</div></body></html>",
        nama = esc(&d.nama),
        entitas = esc(&d.entitas),
        jabatan = esc(&d.jabatan),
        telp = esc(&format_phone_dak(&d.telp)),
        alamat = esc_multiline(&d.alamat),
        q_cek = checked(is_qardh),
        m_cek = checked(is_murabahah),
        rasio_aman = verif_rasio_aman,
        rasio_tidak = verif_rasio_tidak,
        rekom_setuju = rekom_setuju,
        rekom_tolak = rekom_tolak,
        rekom_tunda = rekom_tunda,
        catatan = esc_multiline(&d.catatan_verifikasi),
        tanggal = tanggal,
    )
}

// ---------------------------------------------------------------------------
// UI
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct DakSignals {
    nama: Signal<String>,
    entitas: Signal<String>,
    jabatan: Signal<String>,
    telp: Signal<String>,
    alamat: Signal<String>,
    jenis: Signal<String>,
    nominal_qardh: Signal<String>,
    tenor_qardh: Signal<String>,
    nama_barang: Signal<String>,
    spesifikasi: Signal<String>,
    harga_barang: Signal<String>,
    tenor_barang: Signal<String>,
    rasio: Signal<String>,
    rekomendasi: Signal<String>,
    catatan_verifikasi: Signal<String>,
    tanggal: Signal<String>,
    ttd_nama: Signal<String>,
    mengetahui: Signal<String>,
    menyetujui: Signal<String>,
}

impl DakSignals {
    fn data(&self) -> DakData {
        DakData {
            nama: (self.nama)(),
            entitas: (self.entitas)(),
            jabatan: (self.jabatan)(),
            telp: (self.telp)(),
            alamat: (self.alamat)(),
            jenis: (self.jenis)(),
            nominal_qardh: (self.nominal_qardh)(),
            tenor_qardh: (self.tenor_qardh)(),
            nama_barang: (self.nama_barang)(),
            spesifikasi: (self.spesifikasi)(),
            harga_barang: (self.harga_barang)(),
            tenor_barang: (self.tenor_barang)(),
            rasio: (self.rasio)(),
            rekomendasi: (self.rekomendasi)(),
            catatan_verifikasi: (self.catatan_verifikasi)(),
            tanggal: (self.tanggal)(),
            ttd_nama: (self.ttd_nama)(),
            mengetahui: (self.mengetahui)(),
            menyetujui: (self.menyetujui)(),
        }
    }
}

#[component]
pub fn Dak() -> Element {
    let mut ds = DakSignals {
        nama: use_signal(String::new),
        entitas: use_signal(String::new),
        jabatan: use_signal(String::new),
        telp: use_signal(String::new),
        alamat: use_signal(String::new),
        jenis: use_signal(|| "qardh".to_string()),
        nominal_qardh: use_signal(String::new),
        tenor_qardh: use_signal(String::new),
        nama_barang: use_signal(String::new),
        spesifikasi: use_signal(String::new),
        harga_barang: use_signal(String::new),
        tenor_barang: use_signal(String::new),
        rasio: use_signal(String::new),
        rekomendasi: use_signal(String::new),
        catatan_verifikasi: use_signal(String::new),
        tanggal: use_signal(|| today_wib()),
        ttd_nama: use_signal(String::new),
        mengetahui: use_signal(|| MENGETAHUI_DEFAULT.to_string()),
        menyetujui: use_signal(|| MENYETUJUI_DEFAULT.to_string()),
    };
    let mut printing = use_signal(|| false);
    let mut notice = use_signal(|| None::<(String, bool)>);

    let mut do_print = move |_| {
        if printing() {
            return;
        }
        let d = ds.data();
        if let Err(err) = validasi_dak(&d) {
            notice.set(Some((err, false)));
            return;
        }
        printing.set(true);
        let html = build_dak_html(&d);
        let base = if d.nama.trim().is_empty() {
            "Form-DAK".to_string()
        } else {
            format!("Form-DAK-{}", d.nama.trim())
        };
        match print_html(&base, &html) {
            Ok(path) => notice.set(Some((
                format!(
                    "Dokumen DAK diekspor ke {} dan dibuka di browser. Gunakan Cetak / Simpan PDF atau Ctrl+P.",
                    path.display()
                ),
                true,
            ))),
            Err(err) => notice.set(Some((err, false))),
        }
        printing.set(false);
    };

    let data = ds.data();
    let is_qardh = data.jenis == "qardh";
    let nominal = parse_rupiah(&data.nominal_qardh);
    let qardh = hitung_qardh(nominal, parse_tenor(&data.tenor_qardh) as f64);
    let harga = parse_rupiah(&data.harga_barang);
    let murabahah = hitung_murabahah(harga, parse_tenor(&data.tenor_barang) as f64);
    let html = build_dak_html(&data);
    let notice_now = notice();
    let rasio_now = (ds.rasio)();
    let rekom_now = (ds.rekomendasi)();
    let q_cicilan = if nominal > 0.0 {
        format_rupiah_dak(qardh.cicilan)
    } else {
        "-".to_string()
    };
    let m_margin = if harga > 0.0 {
        format_rupiah_dak(murabahah.margin)
    } else {
        "-".to_string()
    };
    let m_total = if harga > 0.0 {
        format_rupiah_dak(murabahah.total)
    } else {
        "-".to_string()
    };
    let m_cicilan = if harga > 0.0 {
        format_rupiah_dak(murabahah.cicilan)
    } else {
        "-".to_string()
    };

    rsx! {
        div { class: "tool-doc",
            div { class: "doc-head",
                p { class: "m-sub",
                    "Formulir pengajuan Dana Amanah Karyawan (PT. Elfiqa Karya Triangga): Qardh tanpa margin atau Murabahah margin 8%. Isi form lalu cetak sebagai A4."
                }
            }

            if let Some((text, ok)) = notice_now {
                div { class: if ok { "doc-notice ok" } else { "doc-notice err" }, role: if ok { "status" } else { "alert" },
                    span { "{text}" }
                    button { class: "btn btn-ghost btn-sm", r#type: "button", onclick: move |_| notice.set(None), "Tutup" }
                }
            }

            div { class: "doc-layout",
                div { class: "doc-col",
                    div { class: "card doc-card",
                        h3 { class: "doc-card-title", "I. Data Diri Pemohon" }
                        div { class: "field-row",
                            label { class: "field", span { class: "field-label", "Nama Lengkap *" }
                                input { class: "input", r#type: "text", value: "{ds.nama}", placeholder: "Nama lengkap",
                                    oninput: move |evt| {
                                        let value = evt.value();
                                        ds.nama.set(value.clone());
                                        ds.ttd_nama.set(value.to_uppercase());
                                    },
                                    onkeydown: move |evt| evt.stop_propagation() }
                            }
                            label { class: "field", span { class: "field-label", "Entitas *" }
                                input { class: "input", r#type: "text", value: "{ds.entitas}", placeholder: "Entitas",
                                    oninput: move |evt| ds.entitas.set(evt.value()), onkeydown: move |evt| evt.stop_propagation() }
                            }
                        }
                        div { class: "field-row",
                            label { class: "field", span { class: "field-label", "Jabatan *" }
                                input { class: "input", r#type: "text", value: "{ds.jabatan}", placeholder: "Jabatan",
                                    oninput: move |evt| ds.jabatan.set(evt.value()), onkeydown: move |evt| evt.stop_propagation() }
                            }
                            label { class: "field", span { class: "field-label", "No. Telp *" }
                                input { class: "input", r#type: "text", value: "{ds.telp}", placeholder: "0812-3456-7890",
                                    oninput: move |evt| ds.telp.set(format_phone_dak(&evt.value())), onkeydown: move |evt| evt.stop_propagation() }
                            }
                        }
                        label { class: "field", span { class: "field-label", "Alamat *" }
                            textarea { class: "textarea", value: "{ds.alamat}", placeholder: "Alamat lengkap",
                                oninput: move |evt| ds.alamat.set(evt.value()), onkeydown: move |evt| evt.stop_propagation() }
                        }
                    }

                    div { class: "card doc-card",
                        h3 { class: "doc-card-title", "II. Jenis Pengajuan Bantuan" }
                        div { class: "chip-row",
                            button { class: if is_qardh { "chip active" } else { "chip" }, r#type: "button",
                                onclick: move |_| ds.jenis.set("qardh".to_string()), "Dana Darurat (Qardh)" }
                            button { class: if !is_qardh { "chip active" } else { "chip" }, r#type: "button",
                                onclick: move |_| ds.jenis.set("murabahah".to_string()), "Pembiayaan Barang (Murabahah)" }
                        }
                        p { class: "m-note",
                            if is_qardh {
                                "Qardh: untuk sakit, musibah, pendidikan anak, atau kebutuhan pokok mendesak. Nominal pengembalian sama dengan pinjaman (tanpa margin), tenor maksimal 3 bulan."
                            } else {
                                "Murabahah: untuk pembelian HP kerja, laptop, alat produktif, atau kebutuhan rumah tangga. Margin 8% dari harga barang, tenor maksimal 6 bulan."
                            }
                        }
                    }

                    div { class: "card doc-card",
                        h3 { class: "doc-card-title", "III. Rincian Pengajuan & Kemampuan Cicilan" }
                        if is_qardh {
                            div { class: "field-row",
                                label { class: "field", span { class: "field-label", "Nominal yang Diajukan *" }
                                    input { class: "input", r#type: "text", inputmode: "numeric", value: "{ds.nominal_qardh}", placeholder: "Rp 1.000.000",
                                        oninput: move |evt| ds.nominal_qardh.set(format_rupiah_input(&evt.value())), onkeydown: move |evt| evt.stop_propagation() }
                                }
                                label { class: "field", span { class: "field-label", "Tenor (Bulan, maks 3) *" }
                                    input { class: "input", r#type: "number", min: "1", max: "3", step: "1", value: "{ds.tenor_qardh}", placeholder: "1-3",
                                        oninput: move |evt| ds.tenor_qardh.set(evt.value()), onkeydown: move |evt| evt.stop_propagation() }
                                }
                            }
                            div { class: "doc-summary",
                                div { class: "doc-summary-row", span { "Estimasi Cicilan per Bulan" } strong { "{q_cicilan}" } }
                                div { class: "m-note", "Wajib maksimal 20% dari gaji bersih bulanan." }
                            }
                        } else {
                            label { class: "field", span { class: "field-label", "Nama Barang *" }
                                input { class: "input", r#type: "text", value: "{ds.nama_barang}", placeholder: "Contoh: Laptop kerja",
                                    oninput: move |evt| ds.nama_barang.set(evt.value()), onkeydown: move |evt| evt.stop_propagation() }
                            }
                            label { class: "field", span { class: "field-label", "Spesifikasi *" }
                                textarea { class: "textarea", value: "{ds.spesifikasi}", placeholder: "Spesifikasi barang",
                                    oninput: move |evt| ds.spesifikasi.set(evt.value()), onkeydown: move |evt| evt.stop_propagation() }
                            }
                            div { class: "field-row",
                                label { class: "field", span { class: "field-label", "Harga Barang *" }
                                    input { class: "input", r#type: "text", inputmode: "numeric", value: "{ds.harga_barang}", placeholder: "Rp 5.000.000",
                                        oninput: move |evt| ds.harga_barang.set(format_rupiah_input(&evt.value())), onkeydown: move |evt| evt.stop_propagation() }
                                }
                                label { class: "field", span { class: "field-label", "Tenor (Bulan, maks 6) *" }
                                    input { class: "input", r#type: "number", min: "1", max: "6", step: "1", value: "{ds.tenor_barang}", placeholder: "1-6",
                                        oninput: move |evt| ds.tenor_barang.set(evt.value()), onkeydown: move |evt| evt.stop_propagation() }
                                }
                            }
                            div { class: "doc-summary",
                                div { class: "doc-summary-row", span { "Margin 8%" } span { "{m_margin}" } }
                                div { class: "doc-summary-row", span { "Total Pembiayaan" } span { "{m_total}" } }
                                div { class: "doc-summary-row total", span { "Estimasi Cicilan per Bulan" } span { "{m_cicilan}" } }
                                div { class: "m-note", "Wajib maksimal 20% dari gaji bersih bulanan." }
                            }
                        }
                        p { class: "m-note", "Lampiran gambar/foto belum didukung di aplikasi desktop; dokumen dicetak tanpa lampiran." }
                    }

                    div { class: "card doc-card",
                        h3 { class: "doc-card-title", "V. Bagian Verifikasi (Diisi Pengelola)" }
                        div { class: "field", span { class: "field-label", "Rasio Cicilan (Maks 20% Gaji)" }
                            div { class: "chip-row",
                                button { class: if rasio_now == "Aman" { "chip active" } else { "chip" }, r#type: "button",
                                    onclick: move |_| ds.rasio.set(if (ds.rasio)() == "Aman" { String::new() } else { "Aman".to_string() }), "Aman" }
                                button { class: if rasio_now == "Tidak Aman" { "chip active" } else { "chip" }, r#type: "button",
                                    onclick: move |_| ds.rasio.set(if (ds.rasio)() == "Tidak Aman" { String::new() } else { "Tidak Aman".to_string() }), "Tidak Aman" }
                            }
                        }
                        div { class: "field", span { class: "field-label", "Rekomendasi Pengelola" }
                            div { class: "chip-row",
                                for opsi in ["Disetujui", "Ditolak", "Ditunda"] {
                                    button {
                                        key: "{opsi}",
                                        class: if rekom_now == opsi { "chip active" } else { "chip" },
                                        r#type: "button",
                                        onclick: move |_| ds.rekomendasi.set(if (ds.rekomendasi)() == opsi { String::new() } else { opsi.to_string() }),
                                        "{opsi}"
                                    }
                                }
                            }
                        }
                        label { class: "field", span { class: "field-label", "Catatan" }
                            textarea { class: "textarea", value: "{ds.catatan_verifikasi}", placeholder: "Catatan pengelola (opsional)",
                                oninput: move |evt| ds.catatan_verifikasi.set(evt.value()), onkeydown: move |evt| evt.stop_propagation() }
                        }
                        div { class: "field-row",
                            label { class: "field", span { class: "field-label", "Tanggal Pengajuan *" }
                                input { class: "input", r#type: "date", value: "{ds.tanggal}",
                                    oninput: move |evt| ds.tanggal.set(evt.value()), onkeydown: move |evt| evt.stop_propagation() }
                            }
                            label { class: "field", span { class: "field-label", "Nama Pemohon (TTD)" }
                                input { class: "input", r#type: "text", value: "{ds.ttd_nama}", placeholder: "Nama pada tanda tangan",
                                    oninput: move |evt| ds.ttd_nama.set(evt.value()), onkeydown: move |evt| evt.stop_propagation() }
                            }
                        }
                        div { class: "field-row",
                            label { class: "field", span { class: "field-label", "Mengetahui (HR - GA)" }
                                input { class: "input", r#type: "text", value: "{ds.mengetahui}",
                                    oninput: move |evt| ds.mengetahui.set(evt.value()), onkeydown: move |evt| evt.stop_propagation() }
                            }
                            label { class: "field", span { class: "field-label", "Menyetujui (Accounting)" }
                                input { class: "input", r#type: "text", value: "{ds.menyetujui}",
                                    oninput: move |evt| ds.menyetujui.set(evt.value()), onkeydown: move |evt| evt.stop_propagation() }
                            }
                        }
                    }
                }

                div { class: "doc-col doc-preview-col",
                    div { class: "card doc-card",
                        h3 { class: "doc-card-title", "Preview & Cetak" }
                        div { class: "doc-actions",
                            button { class: "btn btn-primary", r#type: "button", disabled: printing(), onclick: move |_| do_print(()),
                                if printing() { "Menyiapkan..." } else { "Cetak / Simpan PDF" }
                            }
                        }
                        iframe { class: "doc-preview", title: "Preview formulir DAK", srcdoc: "{html}" }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> DakData {
        DakData {
            nama: "Budi Santoso".into(),
            entitas: "PT EKT".into(),
            jabatan: "Staff".into(),
            telp: "0812-3456-7890".into(),
            alamat: "Bandung".into(),
            jenis: "qardh".into(),
            nominal_qardh: "3.000.000".into(),
            tenor_qardh: "3".into(),
            tanggal: "2026-12-30".into(),
            ttd_nama: "BUDI SANTOSO".into(),
            mengetahui: MENGETAHUI_DEFAULT.into(),
            menyetujui: MENYETUJUI_DEFAULT.into(),
            ..Default::default()
        }
    }

    #[test]
    fn parse_and_format_rupiah() {
        assert_eq!(parse_rupiah("3.000.000"), 3_000_000.0);
        assert_eq!(parse_rupiah("Rp 1.500.000"), 1_500_000.0);
        assert_eq!(parse_rupiah(""), 0.0);
        assert_eq!(parse_rupiah("abc"), 0.0);
        assert_eq!(format_rupiah_input("3000000"), "3.000.000");
        assert_eq!(format_rupiah_input("001500"), "1.500");
        assert_eq!(format_rupiah_input("000"), "0");
        assert_eq!(format_rupiah_input("abc"), "");
        assert_eq!(format_ribuan(333_333.4), "333.333");
        assert_eq!(format_rupiah_dak(1_000_000.0), "Rp 1.000.000");
    }

    #[test]
    fn phone_formatting_groups_digits_and_caps_13() {
        assert_eq!(format_phone_dak("081234567890"), "0812-3456-7890");
        assert_eq!(format_phone_dak("0812"), "0812");
        assert_eq!(format_phone_dak("0812345"), "0812-345");
        assert_eq!(format_phone_dak("0812-3456-7890-9999"), "0812-3456-78909");
        assert_eq!(format_phone_dak("abc"), "");
    }

    #[test]
    fn qardh_calc_matches_manual_samples_and_clamps_tenor() {
        // 3.000.000 / 3 bulan = 1.000.000
        let a = hitung_qardh(3_000_000.0, 3.0);
        assert_eq!(a.tenor, 3);
        assert_eq!(a.cicilan, 1_000_000.0);

        // 1.000.000 / 3 bulan = 333.333,33...
        let b = hitung_qardh(1_000_000.0, 3.0);
        assert!((b.cicilan - 333_333.333_333).abs() < 0.001);

        // tenor di atas 3 dibatasi 3, kosong/0 jadi 1, negatif jadi 1
        assert_eq!(hitung_qardh(900_000.0, 9.0).tenor, 3);
        assert_eq!(hitung_qardh(900_000.0, 0.0).tenor, 1);
        assert_eq!(hitung_qardh(900_000.0, -2.0).tenor, 1);
        assert_eq!(hitung_qardh(-500.0, 2.0).cicilan, 0.0);
        assert_eq!(hitung_qardh(f64::NAN, f64::NAN).cicilan, 0.0);
    }

    #[test]
    fn murabahah_calc_matches_manual_samples_and_clamps_tenor() {
        // 5.000.000 + margin 8% (400.000) = 5.400.000; /4 = 1.350.000
        let a = hitung_murabahah(5_000_000.0, 4.0);
        assert_eq!(a.margin, 400_000.0);
        assert_eq!(a.total, 5_400_000.0);
        assert_eq!(a.cicilan, 1_350_000.0);
        assert_eq!(a.tenor, 4);

        // 185.000 + 8% (14.800) = 199.800; /6 = 33.300
        let b = hitung_murabahah(185_000.0, 6.0);
        assert_eq!(b.margin, 14_800.0);
        assert_eq!(b.total, 199_800.0);
        assert_eq!(b.cicilan, 33_300.0);

        assert_eq!(hitung_murabahah(100_000.0, 99.0).tenor, 6);
        assert_eq!(hitung_murabahah(100_000.0, 0.0).tenor, 1);
        assert_eq!(hitung_murabahah(0.0, 3.0).cicilan, 0.0);
        assert_eq!(hitung_murabahah(0.0, 3.0).margin, 0.0);
    }

    #[test]
    fn validation_rejects_incomplete_or_invalid_numbers() {
        let mut d = sample();
        assert!(validasi_dak(&d).is_ok());

        d.nama = " ".into();
        assert!(validasi_dak(&d).unwrap_err().contains("Data Diri"));
        d = sample();
        d.tanggal = String::new();
        assert!(validasi_dak(&d).unwrap_err().contains("Tanggal Pengajuan"));
        d = sample();
        d.nominal_qardh = "0".into();
        assert!(validasi_dak(&d).unwrap_err().contains("Nominal"));
        d = sample();
        d.tenor_qardh = "4".into();
        assert!(validasi_dak(&d).unwrap_err().contains("Tenor Qardh"));
        d = sample();
        d.tenor_qardh = "abc".into();
        assert!(validasi_dak(&d).unwrap_err().contains("Tenor Qardh"));

        let mut m = sample();
        m.jenis = "murabahah".into();
        m.nama_barang = "Laptop".into();
        m.spesifikasi = "14 inch".into();
        m.harga_barang = "5.000.000".into();
        m.tenor_barang = "4".into();
        assert!(validasi_dak(&m).is_ok());
        m.harga_barang = "0".into();
        assert!(validasi_dak(&m).unwrap_err().contains("Harga barang"));
        m.harga_barang = "5.000.000".into();
        m.tenor_barang = "7".into();
        assert!(validasi_dak(&m).unwrap_err().contains("Tenor Murabahah"));
        m.tenor_barang = "4".into();
        m.spesifikasi = String::new();
        assert!(validasi_dak(&m).unwrap_err().contains("Murabahah"));
    }

    #[test]
    fn dak_html_escapes_text_and_shows_calc_values() {
        let mut d = sample();
        d.nama = "Budi <script>alert(1)</script>".into();
        d.alamat = "Jl. A & B <b>".into();
        d.catatan_verifikasi = "Catatan <img src=x>\nbaris 2".into();
        d.rasio = "Aman".into();
        d.rekomendasi = "Disetujui".into();
        let html = build_dak_html(&d);
        assert!(!html.contains("<script>alert(1)</script>"));
        assert!(html.contains("Budi &lt;script&gt;alert(1)&lt;/script&gt;"));
        assert!(html.contains("Jl. A &amp; B &lt;b&gt;"));
        assert!(!html.contains("<img src=x"));
        assert!(html.contains("Catatan &lt;img src=x&gt;<br>baris 2"));
        assert!(html.contains("3.000.000"));
        assert!(html.contains("1.000.000"));
        assert!(html.contains("[x] <b>Dana Darurat (Qardh)</b>"));
        assert!(html.contains("[ ] <b>Pembiayaan Barang (Murabahah)</b>"));
        assert!(html.contains("[x] Aman"));
        assert!(html.contains("[x] Disetujui"));
        assert!(html.contains("30 Desember 2026"));
        assert!(html.contains("PT. ELFIQA KARYA TRIANGGA"));
        assert!(html.contains("R.M TAQWA"));
        assert!(html.contains("SALSA MEIDA H.P"));
    }

    #[test]
    fn dak_html_murabahah_shows_margin_total_cicilan() {
        let mut d = sample();
        d.jenis = "murabahah".into();
        d.nama_barang = "Laptop <kerja>".into();
        d.spesifikasi = "RAM 16GB".into();
        d.harga_barang = "5.000.000".into();
        d.tenor_barang = "4".into();
        let html = build_dak_html(&d);
        assert!(html.contains("Laptop &lt;kerja&gt;"));
        assert!(html.contains("400.000"));
        assert!(html.contains("5.400.000"));
        assert!(html.contains("1.350.000"));
        assert!(html.contains("[ ] <b>Dana Darurat (Qardh)</b>"));
        assert!(html.contains("[x] <b>Pembiayaan Barang (Murabahah)</b>"));
        // Bagian Qardh kosong saat jenis Murabahah
        assert!(!html.contains("3.000.000"));
    }
}
