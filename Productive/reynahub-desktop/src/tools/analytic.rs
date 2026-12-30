use std::cmp::Ordering;

use chrono::{Datelike, Duration, NaiveDate};
use dioxus::prelude::*;
use serde_json::{json, Value};

use crate::config::{ANALYTIC_SUPABASE_ANON_KEY, ANALYTIC_SUPABASE_URL};
use crate::core::date::{now_wib, parse_ymd};
use crate::core::http::{friendly_error, http_client, status_error};
use crate::tools::faktur::{format_int_dots, format_rp};

// ---------------------------------------------------------------------------
// Logika murni (diuji unit test)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComparisonMode {
    Rolling,
    Monthly,
}

impl ComparisonMode {
    pub fn key(self) -> &'static str {
        match self {
            ComparisonMode::Rolling => "rolling",
            ComparisonMode::Monthly => "monthly",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ComparisonMode::Rolling => "Rolling N hari sebelumnya",
            ComparisonMode::Monthly => "Bulan sebelumnya (tanggal sama)",
        }
    }

    pub fn parse(raw: &str) -> Self {
        match raw.trim().to_lowercase().as_str() {
            "monthly" => ComparisonMode::Monthly,
            _ => ComparisonMode::Rolling,
        }
    }
}

pub fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

/// Rentang default: bulan berjalan penuh (tanggal 1 s.d. akhir bulan) dari tanggal acuan WIB.
pub fn default_month_range(today: NaiveDate) -> (NaiveDate, NaiveDate) {
    let first = NaiveDate::from_ymd_opt(today.year(), today.month(), 1).unwrap_or(today);
    let last = NaiveDate::from_ymd_opt(today.year(), today.month(), days_in_month(today.year(), today.month()))
        .unwrap_or(today);
    (first, last)
}

/// Validasi input tanggal `YYYY-MM-DD`; mengembalikan pesan Indonesia bila tidak valid.
pub fn validate_date_range(start: &str, end: &str) -> Result<(NaiveDate, NaiveDate), String> {
    let s = parse_ymd(start).ok_or_else(|| "Tanggal mulai tidak valid (format YYYY-MM-DD).".to_string())?;
    let e = parse_ymd(end).ok_or_else(|| "Tanggal akhir tidak valid (format YYYY-MM-DD).".to_string())?;
    if s > e {
        return Err("Tanggal mulai melebihi tanggal akhir.".to_string());
    }
    Ok((s, e))
}

fn shift_month_clamp(date: NaiveDate, delta_months: i32) -> Option<NaiveDate> {
    let total = date.year() * 12 + date.month0() as i32 + delta_months;
    let year = total.div_euclid(12);
    let month0 = total.rem_euclid(12) as u32;
    let month = month0 + 1;
    let day = date.day().min(days_in_month(year, month));
    NaiveDate::from_ymd_opt(year, month, day)
}

/// Rentang periode pembanding, sama dengan `hitungRentangPembanding` web:
/// - monthly: tanggal sama bulan sebelumnya dengan clamp ke akhir bulan (31 Mar -> 28/29 Feb).
/// - rolling: N hari tepat sebelum rentang (N = jumlah hari inklusif rentang ini).
pub fn previous_range(start: NaiveDate, end: NaiveDate, mode: ComparisonMode) -> (NaiveDate, NaiveDate) {
    match mode {
        ComparisonMode::Monthly => {
            let p_start = shift_month_clamp(start, -1).unwrap_or(start);
            let p_end = shift_month_clamp(end, -1).unwrap_or(end);
            (p_start, p_end)
        }
        ComparisonMode::Rolling => {
            let total_days = ((end - start).num_days() + 1).max(1);
            let p_end = start.pred_opt().unwrap_or(start);
            let p_start = p_end - Duration::days(total_days - 1);
            (p_start, p_end)
        }
    }
}

/// Filter kategori kosong berarti semua; data kategori di backend selalu uppercase.
pub fn normalize_category(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        "ALL".to_string()
    } else {
        trimmed.to_uppercase()
    }
}

/// Payload RPC `rekap_dashboard` dengan nama parameter persis seperti web.
pub fn build_rpc_params(
    start: NaiveDate,
    end: NaiveDate,
    prev_start: NaiveDate,
    prev_end: NaiveDate,
    kat_filter: &str,
    pel_filter: &str,
) -> Value {
    let pel_trim = pel_filter.trim();
    let pel = if pel_trim.is_empty() {
        "ALL".to_string()
    } else {
        pel_trim.to_uppercase()
    };
    json!({
        "p_start": start.format("%Y-%m-%d").to_string(),
        "p_end": end.format("%Y-%m-%d").to_string(),
        "p_start_lalu": prev_start.format("%Y-%m-%d").to_string(),
        "p_end_lalu": prev_end.format("%Y-%m-%d").to_string(),
        "p_kat_filter": normalize_category(kat_filter),
        "p_pel_filter": pel
    })
}

/// PostgREST kadang mengembalikan jsonb scalar langsung, `[ {...} ]`, atau `[ {"rekap_dashboard": {...}} ]`.
pub fn normalize_rekap_payload(value: &Value) -> Result<Value, String> {
    match value {
        Value::Array(items) => {
            if items.len() != 1 {
                return Err("Respons rekap tidak dikenali.".to_string());
            }
            let first = &items[0];
            if let Some(inner) = first.get("rekap_dashboard") {
                if inner.is_object() {
                    return Ok(inner.clone());
                }
            }
            if first.is_object() {
                return Ok(first.clone());
            }
            Err("Respons rekap tidak dikenali.".to_string())
        }
        Value::Object(map) => {
            if !map.contains_key("kpi") && !map.contains_key("net") {
                if let Some(inner) = map.get("rekap_dashboard") {
                    if inner.is_object() {
                        return Ok(inner.clone());
                    }
                }
            }
            Ok(value.clone())
        }
        _ => Err("Respons rekap tidak dikenali.".to_string()),
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AnalyticKpi {
    pub sales: f64,
    pub sales_qty: f64,
    pub retur: f64,
    pub retur_qty: f64,
    pub trx: f64,
    pub cogs: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AnalyticNet {
    pub net_sales: f64,
    pub net_sales_lalu: f64,
    pub gross_profit: f64,
    pub net_profit: f64,
    pub net_profit_lalu: f64,
    pub net_margin: f64,
    pub opex_ratio: f64,
    pub run_rate: f64,
    pub daily_velocity: f64,
    pub aov_skrg: f64,
    pub aov_lalu: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProdukRekap {
    pub nama: String,
    pub qty: f64,
    pub sales: f64,
    pub cogs: f64,
    pub retur_qty: f64,
    pub retur_rp: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TrendPoint {
    pub label: String,
    pub label_lalu: String,
    pub sales: f64,
    pub retur: f64,
    pub sales_lalu: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AnalyticRekap {
    pub kpi: AnalyticKpi,
    pub kpi_lalu: AnalyticKpi,
    pub net: AnalyticNet,
    pub total_biaya: f64,
    pub total_biaya_lalu: f64,
    pub omzet_baru: f64,
    pub omzet_lama: f64,
    pub target: f64,
    pub kategori: Vec<(String, f64)>,
    pub kategori_lalu: Vec<(String, f64)>,
    pub produk: Vec<ProdukRekap>,
    pub trend: Vec<TrendPoint>,
    pub rekap_hari: Vec<(String, f64)>,
    pub kontributor: Vec<(String, f64)>,
    pub nota_count: f64,
    pub last_order: Option<String>,
    pub hpp_kosong: usize,
}

fn num_at(v: Option<&Value>, key: &str) -> f64 {
    opt_num_at(v, key).unwrap_or(0.0)
}

fn opt_num_at(v: Option<&Value>, key: &str) -> Option<f64> {
    match v?.get(key)? {
        Value::Number(n) => n.as_f64().filter(|x| x.is_finite()),
        Value::String(s) => s.trim().parse::<f64>().ok().filter(|x| x.is_finite()),
        _ => None,
    }
}

fn str_at(v: &Value, key: &str) -> String {
    v.get(key).and_then(Value::as_str).unwrap_or("").trim().to_string()
}

fn parse_kpi(v: Option<&Value>) -> AnalyticKpi {
    AnalyticKpi {
        sales: num_at(v, "sales"),
        sales_qty: num_at(v, "salesQty"),
        retur: num_at(v, "retur"),
        retur_qty: num_at(v, "returQty"),
        trx: num_at(v, "trx"),
        cogs: num_at(v, "cogs"),
    }
}

fn parse_num_map(v: Option<&Value>) -> Vec<(String, f64)> {
    let mut out: Vec<(String, f64)> = v
        .and_then(Value::as_object)
        .map(|m| {
            m.iter()
                .filter_map(|(k, val)| {
                    let n = match val {
                        Value::Number(n) => n.as_f64(),
                        Value::String(s) => s.trim().parse::<f64>().ok(),
                        _ => None,
                    }?;
                    if n.is_finite() {
                        Some((k.clone(), n))
                    } else {
                        None
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(Ordering::Equal).then(a.0.cmp(&b.0)));
    out
}

/// Petakan respons RPC ke struktur tampilan (field mengikuti `terapkanRekapSupabase` web).
pub fn parse_rekap_response(value: &Value) -> Result<AnalyticRekap, String> {
    let normalized = normalize_rekap_payload(value)?;
    let root = normalized
        .as_object()
        .ok_or_else(|| "Respons rekap tidak dikenali.".to_string())?;
    let known = ["kpi", "kpiLalu", "net", "produkDetail", "kategori", "trend"]
        .iter()
        .any(|k| root.contains_key(*k));
    if !known {
        return Err("Respons rekap tidak dikenali.".to_string());
    }
    let root_val = &normalized;
    let kpi = parse_kpi(root_val.get("kpi"));
    let kpi_lalu = parse_kpi(root_val.get("kpiLalu"));
    let net_v = root_val.get("net");
    let total_biaya = num_at(Some(root_val), "totalBiaya");
    let total_biaya_lalu = num_at(Some(root_val), "totalBiayaLalu");
    let net_sales = opt_num_at(net_v, "netSales").unwrap_or(kpi.sales - kpi.retur);
    let net_sales_lalu = opt_num_at(net_v, "netSalesLalu").unwrap_or(kpi_lalu.sales - kpi_lalu.retur);
    let gross_profit = opt_num_at(net_v, "grossProfit").unwrap_or(net_sales - kpi.cogs);
    let net_profit = opt_num_at(net_v, "netProfit").unwrap_or(gross_profit - total_biaya);
    let net_profit_lalu = opt_num_at(net_v, "netProfitLalu")
        .unwrap_or((kpi_lalu.sales - kpi_lalu.retur - kpi_lalu.cogs) - total_biaya_lalu);
    let net_margin = opt_num_at(net_v, "netMargin").unwrap_or(if net_sales > 0.0 {
        net_profit / net_sales * 100.0
    } else {
        0.0
    });
    let opex_ratio = opt_num_at(net_v, "opexRatio").unwrap_or(if net_sales > 0.0 {
        total_biaya / net_sales * 100.0
    } else {
        0.0
    });
    let net = AnalyticNet {
        net_sales,
        net_sales_lalu,
        gross_profit,
        net_profit,
        net_profit_lalu,
        net_margin,
        opex_ratio,
        run_rate: opt_num_at(net_v, "runRate").unwrap_or(0.0),
        daily_velocity: opt_num_at(net_v, "dailyVelocity").unwrap_or(0.0),
        aov_skrg: opt_num_at(net_v, "aovSkrg").unwrap_or_else(|| if kpi.trx > 0.0 { net_sales / kpi.trx } else { 0.0 }),
        aov_lalu: opt_num_at(net_v, "aovLalu").unwrap_or(0.0),
    };

    let mut produk: Vec<ProdukRekap> = root_val
        .get("produkDetail")
        .and_then(Value::as_object)
        .map(|map| {
            map.iter()
                .filter_map(|(nama, val)| {
                    val.as_object().map(|_| ProdukRekap {
                        nama: nama.clone(),
                        qty: num_at(Some(val), "qty"),
                        sales: num_at(Some(val), "sales"),
                        cogs: num_at(Some(val), "cogs"),
                        retur_qty: num_at(Some(val), "returQty"),
                        retur_rp: num_at(Some(val), "returRp"),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    produk.sort_by(|a, b| {
        b.sales
            .partial_cmp(&a.sales)
            .unwrap_or(Ordering::Equal)
            .then(a.nama.cmp(&b.nama))
    });
    let hpp_kosong = produk
        .iter()
        .filter(|p| p.sales > 0.0 && p.qty > 0.0 && p.cogs <= 0.0)
        .count();

    let trend: Vec<TrendPoint> = root_val
        .get("trend")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|p| {
                    p.as_object().map(|_| TrendPoint {
                        label: str_at(p, "label"),
                        label_lalu: str_at(p, "labelLalu"),
                        sales: num_at(Some(p), "sales"),
                        retur: num_at(Some(p), "retur"),
                        sales_lalu: num_at(Some(p), "salesLalu"),
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    let rekap_hari: Vec<(String, f64)> = ["Senin", "Selasa", "Rabu", "Kamis", "Jumat", "Sabtu", "Minggu"]
        .iter()
        .map(|hari| ((*hari).to_string(), num_at(root_val.get("rekapHari"), hari)))
        .collect();

    let last_order = root_val
        .get("lastOrder")
        .and_then(Value::as_object)
        .and_then(|m| m.values().filter_map(Value::as_str).filter(|s| !s.is_empty()).max())
        .map(str::to_string);

    let kategori_lalu = parse_num_map(root_val.get("kategoriLalu"));
    let kategori = parse_num_map(root_val.get("kategori"));
    let kontributor = parse_num_map(root_val.get("kontributor"));

    Ok(AnalyticRekap {
        kpi,
        kpi_lalu,
        net,
        total_biaya,
        total_biaya_lalu,
        omzet_baru: num_at(Some(root_val), "omzetBaru"),
        omzet_lama: num_at(Some(root_val), "omzetLama"),
        target: num_at(Some(root_val), "target"),
        kategori,
        kategori_lalu,
        produk,
        trend,
        rekap_hari,
        kontributor,
        nota_count: num_at(root_val.get("basket"), "COUNT"),
        last_order,
        hpp_kosong,
    })
}

/// Format persen satu desimal gaya Indonesia (12.5 -> "12,5%").
pub fn format_pct(value: f64) -> String {
    if !value.is_finite() {
        return "0,0%".to_string();
    }
    format!("{:.1}%", value).replace('.', ",")
}

/// Perubahan relatif terhadap periode pembanding (tanpa emoji).
pub fn format_delta(current: f64, previous: f64) -> String {
    if !current.is_finite() || !previous.is_finite() {
        return "-".to_string();
    }
    if previous == 0.0 {
        if current == 0.0 {
            return "-".to_string();
        }
        return if current > 0.0 { "Baru".to_string() } else { "-".to_string() };
    }
    let diff = (current - previous) / previous.abs() * 100.0;
    if diff == 0.0 {
        "0,0%".to_string()
    } else if diff > 0.0 {
        format!("+{}", format_pct(diff))
    } else {
        format!("-{}", format_pct(diff.abs()))
    }
}

// ---------------------------------------------------------------------------
// Helper grafik (murni, diuji unit test)
// ---------------------------------------------------------------------------

pub const CHART_COLORS: [&str; 8] = [
    "var(--chart-1)",
    "var(--chart-2)",
    "var(--chart-3)",
    "var(--chart-4)",
    "var(--chart-5)",
    "var(--chart-6)",
    "var(--chart-7)",
    "var(--chart-8)",
];

pub fn chart_color(index: usize) -> &'static str {
    CHART_COLORS[index % CHART_COLORS.len()]
}

/// Nada delta pembanding: `up` (membaik), `down` (memburuk), atau `flat`.
pub fn delta_tone(current: f64, previous: f64, higher_is_better: bool) -> &'static str {
    if !current.is_finite() || !previous.is_finite() {
        return "flat";
    }
    if previous == 0.0 {
        if current == 0.0 {
            return "flat";
        }
        let up = current > 0.0;
        return if up == higher_is_better { "up" } else { "down" };
    }
    let diff = current - previous;
    if diff == 0.0 {
        return "flat";
    }
    let up = diff > 0.0;
    if up == higher_is_better { "up" } else { "down" }
}

/// Format rupiah ringkas untuk label sumbu grafik (mis. `Rp 1,2 jt`).
pub fn format_rp_compact(value: f64) -> String {
    if !value.is_finite() {
        return "Rp 0".to_string();
    }
    let a = value.abs();
    if a < 1000.0 {
        return format_rp(value);
    }
    let sign = if value < 0.0 { "-" } else { "" };
    let (scaled, unit) = if a >= 1e12 {
        (a / 1e12, "T")
    } else if a >= 1e9 {
        (a / 1e9, "M")
    } else if a >= 1e6 {
        (a / 1e6, "jt")
    } else {
        (a / 1e3, "rb")
    };
    let text = if scaled >= 100.0 {
        format!("{scaled:.0}")
    } else {
        format!("{scaled:.1}").replace('.', ",")
    };
    format!("{sign}Rp {text} {unit}")
}

/// Koordinat garis tren periode berjalan dan pembanding dalam viewBox SVG.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TrendGeometry {
    pub current: Vec<(f64, f64)>,
    pub previous: Vec<(f64, f64)>,
    pub max_value: f64,
    pub plot_left: f64,
    pub plot_right: f64,
    pub plot_top: f64,
    pub plot_bottom: f64,
}

pub fn trend_geometry(points: &[TrendPoint], width: f64, height: f64) -> TrendGeometry {
    let width = width.max(1.0);
    let height = height.max(1.0);
    let plot_left = 64.0_f64.min(width * 0.25);
    let plot_right = (width - 12.0).max(plot_left + 1.0);
    let plot_top = 14.0_f64.min(height * 0.2);
    let plot_bottom = (height - 26.0).max(plot_top + 1.0);
    let max_value = points
        .iter()
        .map(|p| p.sales.max(p.sales_lalu))
        .filter(|v| v.is_finite())
        .map(|v| v.max(0.0))
        .fold(0.0_f64, f64::max);
    let max_value = if max_value > 0.0 { max_value } else { 1.0 };
    let n = points.len();
    let x_at = |i: usize| -> f64 {
        if n <= 1 {
            plot_left + (plot_right - plot_left) / 2.0
        } else {
            plot_left + (plot_right - plot_left) * i as f64 / (n - 1) as f64
        }
    };
    let y_at = |v: f64| -> f64 {
        let ratio = if v.is_finite() { (v.max(0.0) / max_value).clamp(0.0, 1.0) } else { 0.0 };
        plot_bottom - ratio * (plot_bottom - plot_top)
    };
    let current = points
        .iter()
        .enumerate()
        .map(|(i, p)| (x_at(i), y_at(p.sales)))
        .collect();
    let previous = points
        .iter()
        .enumerate()
        .map(|(i, p)| (x_at(i), y_at(p.sales_lalu)))
        .collect();
    TrendGeometry {
        current,
        previous,
        max_value,
        plot_left,
        plot_right,
        plot_top,
        plot_bottom,
    }
}

pub fn svg_line_path(points: &[(f64, f64)]) -> String {
    let mut out = String::new();
    for (i, (x, y)) in points.iter().enumerate() {
        if i == 0 {
            out.push_str(&format!("M {x:.1} {y:.1}"));
        } else {
            out.push_str(&format!(" L {x:.1} {y:.1}"));
        }
    }
    out
}

pub fn svg_area_path(points: &[(f64, f64)], baseline: f64) -> String {
    let (Some(first), Some(last)) = (points.first(), points.last()) else {
        return String::new();
    };
    format!(
        "{} L {:.1} {baseline:.1} L {:.1} {baseline:.1} Z",
        svg_line_path(points),
        last.0,
        first.0
    )
}

#[derive(Clone, Debug, PartialEq)]
pub struct DonutArc {
    pub index: usize,
    pub pct: f64,
    pub len: f64,
    pub offset: f64,
}

/// Segmen donat untuk SVG `stroke-dasharray`; nilai negatif/nol dilewati.
pub fn donut_arcs(values: &[f64], radius: f64) -> (Vec<DonutArc>, f64) {
    let circumference = 2.0 * std::f64::consts::PI * radius.max(0.0);
    let total: f64 = values
        .iter()
        .filter(|v| v.is_finite() && **v > 0.0)
        .sum();
    if total <= 0.0 || circumference <= 0.0 {
        return (Vec::new(), circumference);
    }
    let mut arcs = Vec::new();
    let mut acc = 0.0;
    for (index, raw) in values.iter().enumerate() {
        if !raw.is_finite() || *raw <= 0.0 {
            continue;
        }
        let frac = raw / total;
        let len = frac * circumference;
        arcs.push(DonutArc {
            index,
            pct: frac * 100.0,
            len,
            offset: acc,
        });
        acc += len;
    }
    (arcs, circumference)
}

#[derive(Clone, Debug, PartialEq)]
pub struct BarRect {
    pub index: usize,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub value: f64,
}

/// Batang vertikal ternormalisasi untuk SVG (nilai negatif dianggap 0).
pub fn vertical_bars(values: &[f64], width: f64, height: f64, gap: f64) -> Vec<BarRect> {
    let n = values.len();
    if n == 0 {
        return Vec::new();
    }
    let width = width.max(0.0);
    let height = height.max(0.0);
    let gap = gap.max(0.0);
    let total_gap = gap * (n - 1) as f64;
    let w = ((width - total_gap) / n as f64).max(0.0);
    let max = values
        .iter()
        .filter(|v| v.is_finite())
        .map(|v| v.max(0.0))
        .fold(0.0_f64, f64::max);
    values
        .iter()
        .enumerate()
        .map(|(index, raw)| {
            let value = if raw.is_finite() { raw.max(0.0) } else { 0.0 };
            let h = if max > 0.0 { value / max * height } else { 0.0 };
            BarRect {
                index,
                x: index as f64 * (w + gap),
                y: height - h,
                w,
                h,
                value,
            }
        })
        .collect()
}

/// Margin kotor produk dalam persen; `None` bila omzet/HPP belum valid.
pub fn product_margin_pct(sales: f64, cogs: f64) -> Option<f64> {
    if sales.is_finite() && sales > 0.0 && cogs.is_finite() && cogs > 0.0 {
        Some((sales - cogs) / sales * 100.0)
    } else {
        None
    }
}

pub fn margin_badge_class(pct: f64) -> &'static str {
    if pct < 0.0 {
        "badge badge-danger"
    } else if pct < 10.0 {
        "badge badge-warning"
    } else {
        "badge badge-success"
    }
}

// ---------------------------------------------------------------------------
// Klien HTTP RPC
// ---------------------------------------------------------------------------

pub struct AnalyticApi {
    client: reqwest::Client,
    url: String,
    key: String,
}

impl AnalyticApi {
    pub fn new() -> Result<Self, String> {
        Ok(Self {
            client: http_client()?,
            url: ANALYTIC_SUPABASE_URL.trim_end_matches('/').to_string(),
            key: ANALYTIC_SUPABASE_ANON_KEY.to_string(),
        })
    }

    pub fn rpc_url(&self) -> String {
        format!("{}/rest/v1/rpc/rekap_dashboard", self.url)
    }

    pub async fn rekap(&self, params: &Value) -> Result<Value, String> {
        let context = "Gagal memuat rekap Analytic";
        let resp = self
            .client
            .post(self.rpc_url())
            .header("apikey", &self.key)
            .header("Authorization", format!("Bearer {}", self.key))
            .header("Content-Type", "application/json")
            .body(params.to_string())
            .send()
            .await
            .map_err(|e| friendly_error(context, &e))?;
        let status = resp.status();
        if !status.is_success() {
            return Err(status_error(context, status.as_u16()));
        }
        resp.json::<Value>()
            .await
            .map_err(|e| friendly_error("Gagal membaca respons Analytic", &e))
    }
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
struct AnalyticSignals {
    start: Signal<String>,
    end: Signal<String>,
    mode: Signal<String>,
    kategori: Signal<String>,
    state: Signal<LoadState>,
    data: Signal<Option<AnalyticRekap>>,
    form_error: Signal<Option<String>>,
}

fn load_rekap(mut s: AnalyticSignals, start: NaiveDate, end: NaiveDate, mode: ComparisonMode, kategori: String) {
    s.state.set(LoadState::Loading);
    s.form_error.set(None);
    let (prev_start, prev_end) = previous_range(start, end, mode);
    let params = build_rpc_params(start, end, prev_start, prev_end, &kategori, "ALL");
    spawn(async move {
        let result = match AnalyticApi::new() {
            Ok(api) => match api.rekap(&params).await {
                Ok(value) => parse_rekap_response(&value),
                Err(err) => Err(err),
            },
            Err(err) => Err(err),
        };
        match result {
            Ok(rekap) => {
                s.data.set(Some(rekap));
                s.state.set(LoadState::Ready);
            }
            Err(err) => s.state.set(LoadState::Failed(err)),
        }
    });
}

fn trigger_load(mut s: AnalyticSignals) {
    match validate_date_range(&(s.start)(), &(s.end)()) {
        Ok((start, end)) => {
            let mode = ComparisonMode::parse(&(s.mode)());
            let kategori = normalize_category(&(s.kategori)());
            load_rekap(s, start, end, mode, kategori);
        }
        Err(err) => s.form_error.set(Some(err)),
    }
}

fn reset_month(mut s: AnalyticSignals) {
    let (start, end) = default_month_range(now_wib().date_naive());
    let start_s = start.format("%Y-%m-%d").to_string();
    let end_s = end.format("%Y-%m-%d").to_string();
    s.start.set(start_s);
    s.end.set(end_s);
    s.form_error.set(None);
    load_rekap(s, start, end, ComparisonMode::parse(&(s.mode)()), normalize_category(&(s.kategori)()));
}

#[component]
pub fn Analytic() -> Element {
    let (def_start, def_end) = default_month_range(now_wib().date_naive());
    let mut s = AnalyticSignals {
        start: use_signal(|| def_start.format("%Y-%m-%d").to_string()),
        end: use_signal(|| def_end.format("%Y-%m-%d").to_string()),
        mode: use_signal(|| "rolling".to_string()),
        kategori: use_signal(String::new),
        state: use_signal(|| LoadState::Loading),
        data: use_signal(|| None::<AnalyticRekap>),
        form_error: use_signal(|| None::<String>),
    };
    let mut started = use_signal(|| false);
    use_effect(move || {
        if started() {
            return;
        }
        started.set(true);
        let (start, end) = default_month_range(now_wib().date_naive());
        load_rekap(s, start, end, ComparisonMode::Rolling, "ALL".to_string());
    });

    let start_now = (s.start)();
    let end_now = (s.end)();
    let mode_now = (s.mode)();
    let kat_now = (s.kategori)();
    let state_now = (s.state)();
    let data_now = (s.data)();
    let form_error_now = (s.form_error)();
    let busy = matches!(state_now, LoadState::Loading);

    rsx! {
        div { class: "tool-doc",
            div { class: "card doc-card",
                h3 { class: "doc-card-title", "Filter Rekap" }
                div { class: "field-row",
                    label { class: "field", span { class: "field-label", "Tanggal Mulai (WIB)" }
                        input { class: "input", r#type: "date", value: "{start_now}",
                            oninput: move |evt| s.start.set(evt.value()),
                            onkeydown: move |evt| evt.stop_propagation() }
                    }
                    label { class: "field", span { class: "field-label", "Tanggal Akhir (WIB)" }
                        input { class: "input", r#type: "date", value: "{end_now}",
                            oninput: move |evt| s.end.set(evt.value()),
                            onkeydown: move |evt| evt.stop_propagation() }
                    }
                }
                div { class: "field-row",
                    label { class: "field", span { class: "field-label", "Periode Pembanding" }
                        select { class: "select", value: "{mode_now}",
                            onchange: move |evt| s.mode.set(evt.value()),
                            for m in [ComparisonMode::Rolling, ComparisonMode::Monthly] {
                                option { key: "{m.key()}", value: "{m.key()}", "{m.label()}" }
                            }
                        }
                    }
                    label { class: "field", span { class: "field-label", "Filter Kategori (kosong = semua)" }
                        input { class: "input", r#type: "text", value: "{kat_now}", placeholder: "ALL",
                            oninput: move |evt| s.kategori.set(evt.value()),
                            onkeydown: move |evt| evt.stop_propagation() }
                    }
                }
                if let Some(err) = form_error_now {
                    div { class: "doc-notice err", role: "alert", span { "{err}" } }
                }
                div { class: "doc-actions",
                    button { class: "btn btn-primary", r#type: "button", disabled: busy,
                        onclick: move |_| trigger_load(s),
                        if busy { "Memuat rekap..." } else { "Tampilkan Rekap" }
                    }
                    button { class: "btn btn-secondary", r#type: "button", disabled: busy,
                        onclick: move |_| reset_month(s),
                        "Bulan Berjalan"
                    }
                    span { class: "m-note", "Tanggal dalam WIB. Rentang dibandingkan dengan periode sebelumnya." }
                }
            }

            match state_now {
                LoadState::Loading => rsx! {
                    div { class: "state-panel",
                        div { class: "spinner" }
                        p { "Memuat rekap dashboard..." }
                    }
                },
                LoadState::Failed(err) => rsx! {
                    div { class: "state-panel error", role: "alert",
                        p { class: "state-title", "Gagal memuat rekap" }
                        p { "{err}" }
                        button { class: "btn btn-primary", r#type: "button", onclick: move |_| trigger_load(s), "Coba lagi" }
                    }
                },
                LoadState::Ready => rsx! {
                    if let Some(r) = data_now {
                        RekapView { rekap: r }
                    } else {
                        div { class: "state-panel", "Belum ada data untuk rentang tanggal ini. Ubah rentang lalu klik Tampilkan Rekap." }
                    }
                },
            }
        }
    }
}

#[derive(Clone, PartialEq)]
struct KpiCard {
    label: String,
    value: String,
    sub: String,
    accent: &'static str,
    delta: Option<(String, &'static str)>,
}

#[derive(Props, Clone, PartialEq)]
struct RekapViewProps {
    rekap: AnalyticRekap,
}

#[component]
fn RekapView(props: RekapViewProps) -> Element {
    let r = props.rekap;
    let net = &r.net;
    let kpi = &r.kpi;
    let kpi_lalu = &r.kpi_lalu;
    let loss_rate = if net.net_sales > 0.0 {
        kpi.retur / net.net_sales * 100.0
    } else {
        0.0
    };
    let achievement = if r.target > 0.0 {
        Some(net.net_sales / r.target * 100.0)
    } else {
        None
    };
    let delta_card = |current: f64, previous: f64, higher_is_better: bool| -> Option<(String, &'static str)> {
        Some((
            format_delta(current, previous),
            delta_tone(current, previous, higher_is_better),
        ))
    };
    let mut cards: Vec<KpiCard> = Vec::new();
    cards.push(KpiCard {
        label: "Omzet Bersih".to_string(),
        value: format_rp(net.net_sales),
        sub: format!(
            "Pembanding {} | {} nota",
            format_rp(net.net_sales_lalu),
            format_int_dots(r.nota_count.round() as i64)
        ),
        accent: "var(--chart-1)",
        delta: delta_card(net.net_sales, net.net_sales_lalu, true),
    });
    cards.push(KpiCard {
        label: "Transaksi".to_string(),
        value: format_int_dots(kpi.trx.round() as i64),
        sub: format!(
            "Pembanding {} transaksi",
            format_int_dots(kpi_lalu.trx.round() as i64)
        ),
        accent: "var(--chart-6)",
        delta: delta_card(kpi.trx, kpi_lalu.trx, true),
    });
    cards.push(KpiCard {
        label: "Laba Bersih".to_string(),
        value: format_rp(net.net_profit),
        sub: format!(
            "Margin {} | pembanding {}",
            format_pct(net.net_margin),
            format_rp(net.net_profit_lalu)
        ),
        accent: "var(--chart-2)",
        delta: delta_card(net.net_profit, net.net_profit_lalu, true),
    });
    cards.push(KpiCard {
        label: "Retur".to_string(),
        value: format_rp(kpi.retur),
        sub: format!(
            "Pembanding {} | {} unit | loss rate {}",
            format_rp(kpi_lalu.retur),
            format_int_dots(kpi.retur_qty.round() as i64),
            format_pct(loss_rate)
        ),
        accent: "var(--chart-4)",
        delta: delta_card(kpi.retur, kpi_lalu.retur, false),
    });
    cards.push(KpiCard {
        label: "Omzet Kotor".to_string(),
        value: format_rp(kpi.sales),
        sub: format!(
            "{} unit | AOV {}",
            format_int_dots(kpi.sales_qty.round() as i64),
            format_rp(net.aov_skrg)
        ),
        accent: "var(--chart-1)",
        delta: None,
    });
    cards.push(KpiCard {
        label: "HPP".to_string(),
        value: format_rp(kpi.cogs),
        sub: format!("Gross profit {}", format_rp(net.gross_profit)),
        accent: "var(--chart-3)",
        delta: None,
    });
    cards.push(KpiCard {
        label: "Biaya Operasional".to_string(),
        value: format_rp(r.total_biaya),
        sub: format!(
            "Rasio {} | pembanding {}",
            format_pct(net.opex_ratio),
            format_rp(r.total_biaya_lalu)
        ),
        accent: "var(--chart-7)",
        delta: delta_card(r.total_biaya, r.total_biaya_lalu, false),
    });
    if let Some(pct) = achievement {
        cards.push(KpiCard {
            label: "Target Penjualan".to_string(),
            value: format_rp(r.target),
            sub: format!(
                "Pencapaian {} | selisih {}",
                format_pct(pct),
                format_rp(r.target - net.net_sales)
            ),
            accent: "var(--chart-5)",
            delta: None,
        });
    } else {
        cards.push(KpiCard {
            label: "Target Penjualan".to_string(),
            value: "-".to_string(),
            sub: "Belum diatur di settings".to_string(),
            accent: "var(--chart-5)",
            delta: None,
        });
    }

    let kategori_total: f64 = r.kategori.iter().map(|(_, v)| v.max(0.0)).sum();
    let kategori_max = r
        .kategori
        .iter()
        .map(|(_, v)| v.abs())
        .fold(0.0_f64, f64::max)
        .max(1.0);
    let kategori_bars: Vec<(String, f64, String, Option<String>, &'static str)> = r
        .kategori
        .iter()
        .take(15)
        .enumerate()
        .map(|(idx, (nama, nilai))| {
            let width = nilai.abs() / kategori_max * 100.0;
            let lalu = r
                .kategori_lalu
                .iter()
                .find(|(k, _)| k == nama)
                .map(|(_, v)| *v);
            let note = lalu.map(|prev| {
                format!(
                    "Pembanding {} ({}) | porsi {}",
                    format_rp(prev),
                    format_delta(*nilai, prev),
                    format_pct(if kategori_total > 0.0 {
                        nilai.max(0.0) / kategori_total * 100.0
                    } else {
                        0.0
                    })
                )
            });
            (
                nama.clone(),
                width,
                format_rp(*nilai),
                note,
                chart_color(idx),
            )
        })
        .collect();
    let (kategori_donut, kategori_circ): (Vec<(String, f64, f64, f64, &'static str, String)>, f64) = {
        let values: Vec<f64> = r.kategori.iter().map(|(_, v)| *v).collect();
        let (arcs, circ) = donut_arcs(&values, 42.0);
        let rows = arcs
            .iter()
            .filter_map(|arc| {
                let (nama, nilai) = r.kategori.get(arc.index)?;
                Some((
                    nama.clone(),
                    arc.pct,
                    arc.len,
                    arc.offset,
                    chart_color(arc.index),
                    format_rp(*nilai),
                ))
            })
            .collect();
        (rows, circ)
    };
    let produk_max = r
        .produk
        .iter()
        .map(|p| p.sales.abs())
        .fold(0.0_f64, f64::max)
        .max(1.0);
    let produk_tampil = r.produk.iter().take(25).cloned().collect::<Vec<_>>();
    let produk_more = r.produk.len().saturating_sub(25);
    let produk_more_note = format!("Menampilkan 25 produk teratas dari {} produk.", r.produk.len());
    let trend_more_note = format!(
        "Menampilkan 31 titik terakhir dari {} titik tren.",
        r.trend.len()
    );
    let last_order_note = r.last_order.as_ref().map(|last| {
        format!(
            "Order terakhir pada rentang: {last} | Omzet baru {} | Omzet lama {}",
            format_rp(r.omzet_baru),
            format_rp(r.omzet_lama)
        )
    });
    let kontributor_tampil = r.kontributor.iter().take(10).cloned().collect::<Vec<_>>();
    let hari_values: Vec<f64> = r.rekap_hari.iter().map(|(_, v)| *v).collect();
    let hari_bars_svg = vertical_bars(&hari_values, 320.0, 120.0, 10.0);
    let hari_max = hari_values.iter().fold(0.0_f64, |acc, v| acc.max(*v));
    let trend_start = r.trend.len().saturating_sub(31);
    let trend_tampil = r.trend[trend_start..].to_vec();
    let trend_geo = trend_geometry(&trend_tampil, 640.0, 230.0);
    let trend_cur_path = svg_line_path(&trend_geo.current);
    let trend_prev_path = svg_line_path(&trend_geo.previous);
    let trend_area_path = svg_area_path(&trend_geo.current, trend_geo.plot_bottom);
    let trend_grid: Vec<(f64, String)> = (0..=4)
        .map(|i| {
            let frac = i as f64 / 4.0;
            let y = trend_geo.plot_bottom - frac * (trend_geo.plot_bottom - trend_geo.plot_top);
            (y, format_rp_compact(trend_geo.max_value * frac))
        })
        .collect();
    let trend_x_labels: Vec<(f64, String)> = {
        let n = trend_tampil.len();
        let mut idxs: Vec<usize> = Vec::new();
        if n > 0 {
            idxs.push(0);
            if n > 2 {
                idxs.push(n / 2);
            }
            if n > 1 {
                idxs.push(n - 1);
            }
        }
        idxs.into_iter()
            .filter_map(|i| {
                let pt = trend_geo.current.get(i)?;
                Some((pt.0, trend_tampil.get(i)?.label.clone()))
            })
            .collect()
    };
    let trend_points: Vec<(usize, f64, f64, String)> = trend_tampil
        .iter()
        .enumerate()
        .filter_map(|(i, t)| {
            let pt = trend_geo.current.get(i)?;
            let tip = format!(
                "{} | Omzet {} | Retur {} | Pembanding {} | Selisih {}",
                t.label,
                format_rp(t.sales),
                format_rp(t.retur),
                format_rp(t.sales_lalu),
                format_delta(t.sales, t.sales_lalu)
            );
            Some((i, pt.0, pt.1, tip))
        })
        .collect();

    rsx! {
        if r.hpp_kosong > 0 {
            div { class: "doc-notice err", role: "alert",
                span { "{r.hpp_kosong} produk punya omzet tapi HPP 0/kosong; laba bersih bisa bias. Perbarui HPP di web Analytic." }
            }
        }

        div { class: "summary-grid",
            for (i, card) in cards.iter().enumerate() {
                div { key: "{i}", class: "card summary-card kpi-accent", style: "border-left-color: {card.accent}",
                    div { class: "summary-label", "{card.label}" }
                    div { class: "summary-value", "{card.value}" }
                    div { class: "kpi-sub",
                        if let Some((text, tone)) = card.delta.as_ref() {
                            span { class: "kpi-delta {tone}", "{text}" }
                        }
                        span { class: "m-note", "{card.sub}" }
                    }
                }
            }
        }

        if let Some(note) = last_order_note.as_ref() {
            div { class: "m-note", "{note}" }
        }

        div { class: "m-grid-2",
            div { class: "card m-section",
                h3 { class: "m-section-title",
                    "Top Produk"
                    span { class: "m-section-hint", " (urut omzet, margin berwarna)" }
                }
                if produk_tampil.is_empty() {
                    div { class: "m-note", "Tidak ada data produk pada rentang ini." }
                } else {
                    div { class: "table-wrap",
                        table { class: "data-table",
                            thead {
                                tr {
                                    th { scope: "col", "Produk" }
                                    th { scope: "col", "Qty" }
                                    th { scope: "col", "Omzet" }
                                    th { scope: "col", "Retur" }
                                    th { scope: "col", "Nilai Retur" }
                                    th { scope: "col", "Laba Kotor" }
                                    th { scope: "col", "Margin" }
                                }
                            }
                            tbody {
                                for p in produk_tampil.iter() {
                                    {
                                        let sales_pct = (p.sales.max(0.0) / produk_max * 100.0).clamp(0.0, 100.0);
                                        let margin = product_margin_pct(p.sales, p.cogs);
                                        let has_retur = p.retur_qty > 0.0 || p.retur_rp > 0.0;
                                        rsx! {
                                            tr { key: "{p.nama}",
                                                td { class: "cap-cell", title: "{p.nama}", "{p.nama}" }
                                                td { class: "num", "{format_int_dots(p.qty.round() as i64)}" }
                                                td { class: "num",
                                                    div { class: "cell-bar",
                                                        span { class: "m-hbar-track",
                                                            i { style: "width: {sales_pct:.1}%" }
                                                        }
                                                        span { "{format_rp(p.sales)}" }
                                                    }
                                                }
                                                td { class: if has_retur { "num val-danger" } else { "num" }, "{format_int_dots(p.retur_qty.round() as i64)}" }
                                                td { class: if p.retur_rp > 0.0 { "num val-danger" } else { "num" }, "{format_rp(p.retur_rp)}" }
                                                td { class: if p.sales - p.cogs < 0.0 { "num val-danger" } else { "num" }, "{format_rp(p.sales - p.cogs)}" }
                                                td { class: "num",
                                                    if let Some(m) = margin {
                                                        span { class: margin_badge_class(m), "{format_pct(m)}" }
                                                    } else if p.sales > 0.0 {
                                                        span { class: "badge badge-neutral", "HPP kosong" }
                                                    } else {
                                                        "-"
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    if produk_more > 0 {
                        div { class: "m-note", "{produk_more_note}" }
                    }
                }
            }

            div { class: "card m-section",
                h3 { class: "m-section-title", "Omzet per Kategori" }
                if kategori_bars.is_empty() {
                    div { class: "m-note", "Tidak ada data kategori pada rentang ini." }
                } else {
                    div { class: "donut-wrap",
                        svg { class: "donut-svg", view_box: "0 0 120 120", role: "img",
                            title { "Porsi omzet per kategori" }
                            circle { cx: "60", cy: "60", r: "42", fill: "none", stroke: "var(--muted)", stroke_width: "16" }
                            for seg in kategori_donut.iter() {
                                circle {
                                    key: "{seg.0}",
                                    cx: "60", cy: "60", r: "42", fill: "none",
                                    stroke: "{seg.4}", stroke_width: "16",
                                    stroke_dasharray: "{seg.2:.2} {kategori_circ:.2}",
                                    stroke_dashoffset: "{-seg.3:.2}",
                                    transform: "rotate(-90 60 60)"
                                }
                            }
                            text { x: "60", y: "56", text_anchor: "middle", class: "donut-center-label", "Total" }
                            text { x: "60", y: "72", text_anchor: "middle", class: "donut-center-value", "{format_rp_compact(kategori_total)}" }
                        }
                        div { class: "donut-legend",
                            for (nama, pct, _len, _offset, color, value_text) in kategori_donut.iter() {
                                div { key: "{nama}", class: "donut-legend-row",
                                    i { style: "background: {color}" }
                                    span { class: "cap-cell", title: "{nama}", "{nama}" }
                                    strong { "{format_pct(*pct)} · {value_text}" }
                                }
                            }
                        }
                    }
                    for (nama, width, value_text, note, color) in kategori_bars.iter() {
                        div { key: "{nama}", class: "m-hbar",
                            span { class: "m-hbar-label", title: "{nama}", "{nama}" }
                            div { class: "m-hbar-track",
                                i { style: "width: {width:.1}%; background: {color}" }
                            }
                            strong { class: "m-hbar-val", "{value_text}" }
                        }
                        if let Some(text) = note {
                            div { class: "m-note", "{text}" }
                        }
                    }
                }
            }
        }

        div { class: "card m-section",
            h3 { class: "m-section-title",
                "Tren Penjualan"
                span { class: "m-section-hint", " (omzet berjalan vs pembanding)" }
            }
            if trend_tampil.is_empty() {
                div { class: "m-note", "Tidak ada data tren pada rentang ini." }
            } else {
                div { class: "m-legend chart-legend",
                    span { class: "lg-cur", "Omzet periode ini" }
                    span { class: "lg-prev", "Periode pembanding" }
                }
                div { class: "chart-scroll",
                    svg { class: "chart-svg", view_box: "0 0 640 230", role: "img",
                        title { "Grafik tren penjualan" }
                        for (y, label) in trend_grid.iter() {
                            g {
                                line { x1: "{trend_geo.plot_left:.1}", y1: "{y:.1}", x2: "{trend_geo.plot_right:.1}", y2: "{y:.1}", stroke: "var(--border)", stroke_width: "1", stroke_dasharray: "3 3" }
                                text { x: "{trend_geo.plot_left - 6.0:.1}", y: "{y + 4.0:.1}", text_anchor: "end", class: "chart-axis-text", "{label}" }
                            }
                        }
                        if !trend_area_path.is_empty() {
                            path { d: "{trend_area_path}", fill: "var(--chart-1)", fill_opacity: "0.12" }
                        }
                        if !trend_prev_path.is_empty() {
                            path { d: "{trend_prev_path}", fill: "none", stroke: "var(--chart-reach)", stroke_width: "2", stroke_dasharray: "5 4", stroke_linejoin: "round", stroke_linecap: "round" }
                        }
                        if !trend_cur_path.is_empty() {
                            path { d: "{trend_cur_path}", fill: "none", stroke: "var(--chart-1)", stroke_width: "2.5", stroke_linejoin: "round", stroke_linecap: "round" }
                        }
                        for (i, x, y, tip) in trend_points.iter() {
                            circle { key: "pt-{i}", cx: "{x:.1}", cy: "{y:.1}", r: "3", fill: "var(--card)", stroke: "var(--chart-1)", stroke_width: "2",
                                title { "{tip}" }
                            }
                        }
                        for (x, label) in trend_x_labels.iter() {
                            text { x: "{x:.1}", y: "222", text_anchor: "middle", class: "chart-axis-text", "{label}" }
                        }
                    }
                }
                if r.trend.len() > 31 {
                    div { class: "m-note", "{trend_more_note}" }
                }
                div { class: "table-wrap chart-table",
                    table { class: "data-table",
                        thead {
                            tr {
                                th { scope: "col", "Tanggal" }
                                th { scope: "col", "Omzet" }
                                th { scope: "col", "Retur" }
                                th { scope: "col", "Pembanding" }
                                th { scope: "col", "Selisih" }
                            }
                        }
                        tbody {
                            for (i, t) in trend_tampil.iter().enumerate() {
                                tr { key: "{i}",
                                    td { "{t.label}" }
                                    td { class: "num", "{format_rp(t.sales)}" }
                                    td { class: "num", "{format_rp(t.retur)}" }
                                    td { class: "num", "{format_rp(t.sales_lalu)}" }
                                    td { class: "num", "{format_delta(t.sales, t.sales_lalu)}" }
                                }
                            }
                        }
                    }
                }
            }
        }

        div { class: "m-grid-2",
            div { class: "card m-section",
                h3 { class: "m-section-title",
                    "Omzet per Hari"
                    span { class: "m-section-hint", " (Senin–Minggu)" }
                }
                if r.rekap_hari.iter().all(|(_, v)| *v <= 0.0) {
                    div { class: "m-note", "Belum ada omzet harian pada rentang ini." }
                } else {
                    svg { class: "chart-svg", view_box: "0 0 340 180", role: "img",
                        title { "Grafik omzet per hari" }
                        text { x: "10", y: "12", class: "chart-axis-text", "Maks {format_rp_compact(hari_max)}" }
                        for (i, bar) in hari_bars_svg.iter().enumerate() {
                            {
                                let (hari, nilai) = r.rekap_hari.get(i).cloned().unwrap_or((String::new(), 0.0));
                                let tip = format!("{hari}: {}", format_rp(nilai));
                                rsx! {
                                    g { key: "{hari}",
                                        rect { x: "{bar.x + 8.0:.1}", y: "{bar.y + 28.0:.1}", width: "{bar.w:.1}", height: "{bar.h:.1}", rx: "4", fill: "var(--chart-1)",
                                            title { "{tip}" }
                                        }
                                        text { x: "{bar.x + bar.w / 2.0 + 8.0:.1}", y: "170", text_anchor: "middle", class: "chart-axis-text", "{hari}" }
                                        if bar.h > 0.0 {
                                            text { x: "{bar.x + bar.w / 2.0 + 8.0:.1}", y: "{(bar.y + 28.0 - 5.0).max(22.0):.1}", text_anchor: "middle", class: "chart-value-text", "{format_rp_compact(nilai)}" }
                                        }
                                    }
                                }
                            }
                        }
                        line { x1: "8", y1: "148", x2: "328", y2: "148", stroke: "var(--border)", stroke_width: "1" }
                    }
                }
            }

            div { class: "card m-section",
                h3 { class: "m-section-title", "Kontributor Teratas" }
                if kontributor_tampil.is_empty() {
                    div { class: "m-note", "Belum ada data kontributor." }
                } else {
                    div { class: "table-wrap",
                        table { class: "data-table",
                            thead {
                                tr {
                                    th { scope: "col", "Nama" }
                                    th { scope: "col", "Omzet" }
                                }
                            }
                            tbody {
                                for (nama, nilai) in kontributor_tampil.iter() {
                                    tr { key: "{nama}",
                                        td { class: "cap-cell", title: "{nama}", "{nama}" }
                                        td { class: "num", "{format_rp(*nilai)}" }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        div { class: "m-note",
            "Sumber: RPC rekap_dashboard (anon, read-only). Angka periode berjalan tidak dihitung ulang di klien; pembanding memakai rentang bulan sebelumnya/rolling yang dipilih."
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> NaiveDate {
        parse_ymd(s).expect("tanggal uji valid")
    }

    #[test]
    fn default_month_range_is_full_current_month() {
        assert_eq!(default_month_range(d("2026-12-30")), (d("2026-12-01"), d("2026-12-31")));
        assert_eq!(default_month_range(d("2026-02-15")), (d("2026-02-01"), d("2026-02-28")));
        assert_eq!(default_month_range(d("2028-02-10")), (d("2028-02-01"), d("2028-02-29")));
    }

    #[test]
    fn validate_date_range_rejects_bad_and_reversed_dates() {
        assert_eq!(validate_date_range("2026-01-01", "2026-01-31"), Ok((d("2026-01-01"), d("2026-01-31"))));
        assert!(validate_date_range("01-01-2026", "2026-01-31").is_err());
        assert!(validate_date_range("2026-01-01", "").is_err());
        let err = validate_date_range("2026-02-01", "2026-01-31").expect_err("harus error");
        assert!(err.contains("melebihi"));
    }

    #[test]
    fn previous_range_monthly_clamps_like_web() {
        assert_eq!(
            previous_range(d("2026-01-01"), d("2026-10-31"), ComparisonMode::Monthly),
            (d("2025-12-01"), d("2026-09-30"))
        );
        assert_eq!(
            previous_range(d("2026-03-31"), d("2026-10-31"), ComparisonMode::Monthly),
            (d("2026-02-28"), d("2026-09-30"))
        );
        assert_eq!(
            previous_range(d("2026-01-31"), d("2026-12-31"), ComparisonMode::Monthly),
            (d("2025-12-31"), d("2026-11-30"))
        );
        assert_eq!(
            previous_range(d("2024-03-31"), d("2024-03-31"), ComparisonMode::Monthly),
            (d("2024-02-29"), d("2024-02-29"))
        );
    }

    #[test]
    fn previous_range_rolling_matches_web() {
        assert_eq!(
            previous_range(d("2026-01-01"), d("2026-10-31"), ComparisonMode::Rolling),
            (d("2025-03-03"), d("2025-12-31"))
        );
        assert_eq!(
            previous_range(d("2026-01-01"), d("2026-01-01"), ComparisonMode::Rolling),
            (d("2025-12-31"), d("2025-12-31"))
        );
        assert_eq!(
            previous_range(d("2026-01-08"), d("2026-01-14"), ComparisonMode::Rolling),
            (d("2026-01-01"), d("2026-01-07"))
        );
    }

    #[test]
    fn rpc_params_have_exact_names_and_date_format() {
        let params = build_rpc_params(
            d("2026-12-01"),
            d("2026-12-31"),
            d("2026-11-01"),
            d("2026-11-30"),
            " reseller ",
            "",
        );
        assert_eq!(
            params,
            json!({
                "p_start": "2026-12-01",
                "p_end": "2026-12-31",
                "p_start_lalu": "2026-11-01",
                "p_end_lalu": "2026-11-30",
                "p_kat_filter": "RESELLER",
                "p_pel_filter": "ALL"
            })
        );
        assert_eq!(normalize_category(""), "ALL");
        assert_eq!(normalize_category("umum"), "UMUM");
    }

    #[test]
    fn response_unwraps_postgrest_shapes() {
        let inner = json!({"kpi": {"sales": 100.0}});
        assert_eq!(normalize_rekap_payload(&inner).expect("objek"), inner);
        let wrapped = json!([{"rekap_dashboard": inner}]);
        assert_eq!(normalize_rekap_payload(&wrapped).expect("terbungkus"), inner);
        let array_single = json!([inner]);
        assert_eq!(normalize_rekap_payload(&array_single).expect("array satu"), inner);
        assert!(normalize_rekap_payload(&json!([])).is_err());
        assert!(normalize_rekap_payload(&json!(null)).is_err());
    }

    #[test]
    fn parse_sample_response_extracts_kpi_lists_and_fallback_net() {
        let sample = json!({
            "kpi": {"sales": "1000000", "salesQty": 20, "retur": 100000, "returQty": 2, "trx": 10, "cogs": 400000},
            "kpiLalu": {"sales": 800000, "salesQty": 16, "retur": 50000, "returQty": 1, "trx": 8, "cogs": 320000},
            "net": {"netSales": 900000, "netSalesLalu": 750000, "grossProfit": 500000, "netProfit": 300000, "netProfitLalu": 200000, "netMargin": 33.3, "opexRatio": 22.2, "aovSkrg": 90000, "aovLalu": 93750},
            "totalBiaya": 200000,
            "totalBiayaLalu": 150000,
            "target": "5000000",
            "kategori": {"UMUM": 600000, "RESELLER": 300000},
            "kategoriLalu": {"UMUM": 500000},
            "produkDetail": {
                "B": {"qty": 5, "sales": 500000, "cogs": 200000, "returQty": 0, "returRp": 0},
                "A": {"qty": 10, "sales": 800000, "cogs": 0, "returQty": 2, "returRp": 80000}
            },
            "trend": [
                {"label": "01 Des", "labelLalu": "01 Nov", "sales": 400000, "retur": 0, "salesLalu": 300000, "ts": 0},
                {"label": "02 Des", "sales": 500000, "retur": 100000, "salesLalu": 0, "ts": 1}
            ],
            "rekapHari": {"Senin": 300000, "Sabtu": 600000},
            "kontributor": {"Sari": 700000, "Budi": 200000},
            "basket": {"COUNT": 7},
            "lastOrder": {"Sari": "2026-12-20", "Budi": "2026-12-22"},
            "omzetBaru": 400000,
            "omzetLama": 500000
        });
        let r = parse_rekap_response(&sample).expect("parse");
        assert_eq!(r.kpi.sales, 1_000_000.0);
        assert_eq!(r.net.net_sales, 900_000.0);
        assert_eq!(r.net.net_profit, 300_000.0);
        assert_eq!(r.target, 5_000_000.0);
        assert_eq!(r.kategori[0], ("UMUM".to_string(), 600_000.0));
        assert_eq!(r.produk.len(), 2);
        assert_eq!(r.produk[0].nama, "A");
        assert_eq!(r.hpp_kosong, 1);
        assert_eq!(r.trend.len(), 2);
        assert_eq!(r.trend[1].label_lalu, "");
        assert_eq!(r.rekap_hari[0], ("Senin".to_string(), 300_000.0));
        assert_eq!(r.rekap_hari[5], ("Sabtu".to_string(), 600_000.0));
        assert_eq!(r.kontributor[0], ("Sari".to_string(), 700_000.0));
        assert_eq!(r.nota_count, 7.0);
        assert_eq!(r.last_order.as_deref(), Some("2026-12-22"));
        assert_eq!(r.kategori_lalu, vec![("UMUM".to_string(), 500_000.0)]);
    }

    #[test]
    fn parse_response_derives_net_when_net_block_missing() {
        let sample = json!({
            "kpi": {"sales": 500, "retur": 100, "cogs": 150, "trx": 5},
            "totalBiaya": 50
        });
        let r = parse_rekap_response(&sample).expect("parse");
        assert_eq!(r.net.net_sales, 400.0);
        assert_eq!(r.net.net_profit, 200.0);
        assert_eq!(r.net.net_margin, 50.0);
        assert_eq!(r.net.aov_skrg, 80.0);
        assert_eq!(r.net.net_profit_lalu, 0.0);
    }

    #[test]
    fn parse_response_rejects_unknown_payload() {
        assert!(parse_rekap_response(&json!({"foo": 1})).is_err());
        assert!(parse_rekap_response(&json!([])).is_err());
    }

    #[test]
    fn format_helpers_match_indonesian_style() {
        assert_eq!(format_rp(0.0), "Rp 0");
        assert_eq!(format_rp(1_234_567.0), "Rp 1.234.567");
        assert_eq!(format_rp(-2_500.4), "-Rp 2.500");
        assert_eq!(format_pct(12.345), "12,3%");
        assert_eq!(format_delta(150.0, 100.0), "+50,0%");
        assert_eq!(format_delta(50.0, 100.0), "-50,0%");
        assert_eq!(format_delta(100.0, 100.0), "0,0%");
        assert_eq!(format_delta(100.0, 0.0), "Baru");
        assert_eq!(format_delta(0.0, 0.0), "-");
    }

    #[test]
    fn delta_tone_respects_direction_and_expense_polarity() {
        assert_eq!(delta_tone(150.0, 100.0, true), "up");
        assert_eq!(delta_tone(50.0, 100.0, true), "down");
        assert_eq!(delta_tone(100.0, 100.0, true), "flat");
        assert_eq!(delta_tone(150.0, 100.0, false), "down");
        assert_eq!(delta_tone(50.0, 100.0, false), "up");
        assert_eq!(delta_tone(50.0, 0.0, true), "up");
        assert_eq!(delta_tone(0.0, 0.0, true), "flat");
        assert_eq!(delta_tone(f64::NAN, 1.0, true), "flat");
    }

    #[test]
    fn compact_rp_formats_units() {
        assert_eq!(format_rp_compact(950.0), "Rp 950");
        assert_eq!(format_rp_compact(1_500.0), "Rp 1,5 rb");
        assert_eq!(format_rp_compact(2_500_000.0), "Rp 2,5 jt");
        assert_eq!(format_rp_compact(1_200_000_000.0), "Rp 1,2 M");
        assert_eq!(format_rp_compact(-2_500_000.0), "-Rp 2,5 jt");
        assert_eq!(format_rp_compact(f64::NAN), "Rp 0");
    }

    #[test]
    fn trend_geometry_normalizes_and_handles_edge_cases() {
        let pts = vec![
            TrendPoint { label: "01".into(), label_lalu: "01".into(), sales: 0.0, retur: 0.0, sales_lalu: 50.0 },
            TrendPoint { label: "02".into(), label_lalu: "02".into(), sales: 100.0, retur: 0.0, sales_lalu: 0.0 },
        ];
        let g = trend_geometry(&pts, 640.0, 230.0);
        assert_eq!(g.max_value, 100.0);
        assert_eq!(g.current.len(), 2);
        assert!((g.current[0].1 - g.plot_bottom).abs() < 1e-6);
        assert!((g.current[1].1 - g.plot_top).abs() < 1e-6);
        let mid = (g.plot_top + g.plot_bottom) / 2.0;
        assert!((g.previous[0].1 - mid).abs() < 1e-6);
        assert!((g.previous[1].1 - g.plot_bottom).abs() < 1e-6);
        assert!(g.current[0].0 < g.current[1].0);
        assert!(g.current.iter().all(|(x, _)| *x >= g.plot_left && *x <= g.plot_right));

        let empty = trend_geometry(&[], 640.0, 230.0);
        assert!(empty.current.is_empty() && empty.previous.is_empty());
        assert_eq!(empty.max_value, 1.0);

        let single = trend_geometry(&[pts[0].clone()], 640.0, 230.0);
        assert_eq!(single.current.len(), 1);
        assert!((single.current[0].0 - (single.plot_left + single.plot_right) / 2.0).abs() < 1e-6);
    }

    #[test]
    fn svg_paths_build_line_area_and_handle_empty() {
        assert_eq!(svg_line_path(&[]), "");
        assert_eq!(svg_area_path(&[], 100.0), "");
        let pts = [(10.0, 50.0), (20.0, 40.0), (30.0, 60.0)];
        assert_eq!(svg_line_path(&pts), "M 10.0 50.0 L 20.0 40.0 L 30.0 60.0");
        assert_eq!(
            svg_area_path(&pts, 100.0),
            "M 10.0 50.0 L 20.0 40.0 L 30.0 60.0 L 30.0 100.0 L 10.0 100.0 Z"
        );
    }

    #[test]
    fn donut_arcs_split_circumference_and_skip_invalid() {
        let (empty, circ) = donut_arcs(&[0.0, -1.0], 10.0);
        assert!(empty.is_empty());
        assert!((circ - 2.0 * std::f64::consts::PI * 10.0).abs() < 1e-6);

        let (arcs, circ) = donut_arcs(&[50.0, 0.0, 50.0], 10.0);
        assert_eq!(arcs.len(), 2);
        assert_eq!(arcs[0].index, 0);
        assert_eq!(arcs[1].index, 2);
        assert!((arcs[0].pct - 50.0).abs() < 1e-6);
        assert!((arcs[1].pct - 50.0).abs() < 1e-6);
        assert!((arcs[0].offset).abs() < 1e-6);
        assert!((arcs[1].offset - circ / 2.0).abs() < 1e-6);
        let total: f64 = arcs.iter().map(|a| a.len).sum();
        assert!((total - circ).abs() < 1e-6);
    }

    #[test]
    fn vertical_bars_scale_to_height_and_handle_zero() {
        assert!(vertical_bars(&[], 100.0, 50.0, 5.0).is_empty());
        let bars = vertical_bars(&[0.0, 50.0, 100.0], 100.0, 50.0, 5.0);
        assert_eq!(bars.len(), 3);
        assert_eq!(bars[0].h, 0.0);
        assert!((bars[1].h - 25.0).abs() < 1e-6);
        assert!((bars[2].h - 50.0).abs() < 1e-6);
        assert!((bars[2].y).abs() < 1e-6);
        assert!((bars[0].w - 30.0).abs() < 1e-6);
        assert!((bars[1].x - 35.0).abs() < 1e-6);
        let zeros = vertical_bars(&[0.0, 0.0], 100.0, 50.0, 5.0);
        assert!(zeros.iter().all(|b| b.h == 0.0 && b.h.is_finite()));
    }

    #[test]
    fn product_margin_and_badge_thresholds() {
        assert_eq!(product_margin_pct(200.0, 100.0), Some(50.0));
        assert_eq!(product_margin_pct(200.0, 0.0), None);
        assert_eq!(product_margin_pct(0.0, 100.0), None);
        assert_eq!(product_margin_pct(100.0, 150.0), Some(-50.0));
        assert_eq!(margin_badge_class(-1.0), "badge badge-danger");
        assert_eq!(margin_badge_class(5.0), "badge badge-warning");
        assert_eq!(margin_badge_class(25.0), "badge badge-success");
        assert_eq!(chart_color(0), "var(--chart-1)");
        assert_eq!(chart_color(8), "var(--chart-1)");
    }
}
