use std::collections::{BTreeMap, HashSet};

use chrono::{DateTime, Datelike, Utc};
use dioxus::prelude::*;
use regex::RegexBuilder;
use reqwest::Method;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::config::{SUPABASE_ANON_KEY, SUPABASE_URL, WRITE_TOKEN};
use crate::core::date::{format_short_id, parse_ymd, today_wib, wib_offset};
use crate::core::http::{friendly_error, http_client, status_error};

// ---------------------------------------------------------------------------
// Logika murni (diuji unit test)
// ---------------------------------------------------------------------------

/// Default ekspedisi — kode selalu menang; tabel retur_expeditions hanya menambah.
pub const EXP_DEFAULTS: [(&str, &str); 13] = [
    ("JNE", "JNE"),
    ("J&T", "JT|JD|JY|JX|JP"),
    ("Shopee Xpress", "SPX|SX"),
    ("Sicepat", "SP|SI"),
    ("AnterAja", "AA"),
    ("Ninja", "NV|NI|NINJA"),
    ("Pos Indonesia", "RP|RO|RC|POS"),
    ("Tiki", "TI"),
    ("Wahana", "WH"),
    ("Lion Parcel", "LP"),
    ("Paxel", "PX"),
    ("GoSend", "GO"),
    ("GrabExpress", "GR|GRAB"),
];

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct RawExpedition {
    #[serde(default)]
    pub nama: Option<String>,
    #[serde(default)]
    pub regex: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Expedition {
    pub name: String,
    pub regex: String,
}

pub fn parse_expeditions(value: &Value) -> Result<Vec<Expedition>, String> {
    let arr = value
        .as_array()
        .ok_or_else(|| "Format data ekspedisi dari server tidak dikenali.".to_string())?;
    let rows: Vec<RawExpedition> = serde_json::from_value(Value::Array(arr.clone()))
        .map_err(|e| format!("Format data ekspedisi dari server tidak dikenali: {e}"))?;
    Ok(rows
        .into_iter()
        .filter_map(|r| {
            let name = r.nama.unwrap_or_default().trim().to_string();
            if name.is_empty() {
                None
            } else {
                Some(Expedition {
                    name,
                    regex: r.regex.unwrap_or_default(),
                })
            }
        })
        .collect())
}

/// Gabungkan default dengan tambahan dari database; nama default tidak ditimpa.
pub fn merge_expeditions(extras: &[Expedition]) -> Vec<Expedition> {
    let mut out: Vec<Expedition> = EXP_DEFAULTS
        .iter()
        .map(|(name, regex)| Expedition {
            name: (*name).to_string(),
            regex: (*regex).to_string(),
        })
        .collect();
    let mut seen: HashSet<String> = out.iter().map(|e| e.name.clone()).collect();
    for extra in extras {
        if extra.name.trim().is_empty() || !seen.insert(extra.name.clone()) {
            continue;
        }
        out.push(extra.clone());
    }
    out
}

/// Cocokkan resi dengan regex ekspedisi; regex tidak valid dilewati aman.
pub fn match_regex(resi: &str, config: &[Expedition]) -> Option<String> {
    for exp in config {
        let compiled = RegexBuilder::new(&exp.regex)
            .case_insensitive(true)
            .build();
        if let Ok(re) = compiled {
            if re.is_match(resi) {
                return Some(exp.name.clone());
            }
        }
    }
    None
}

fn prefix_letters(resi: &str) -> String {
    resi.chars()
        .take_while(|c| c.is_ascii_alphabetic())
        .collect::<String>()
        .to_uppercase()
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
struct RawTracking {
    id: Option<i64>,
    resi: Option<String>,
    ekspedisi: Option<String>,
    waktu_scan: Option<String>,
    tanggal: Option<String>,
    operator: Option<String>,
    status: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TrackingRow {
    pub id: i64,
    pub resi: String,
    pub ekspedisi: String,
    pub waktu_scan: String,
    pub tanggal: String,
    pub operator: String,
    pub status: String,
}

pub fn parse_tracking_rows(value: &Value) -> Result<Vec<TrackingRow>, String> {
    let arr = value
        .as_array()
        .ok_or_else(|| "Format data retur dari server tidak dikenali.".to_string())?;
    let rows: Vec<RawTracking> = serde_json::from_value(Value::Array(arr.clone()))
        .map_err(|e| format!("Format data retur dari server tidak dikenali: {e}"))?;
    Ok(rows
        .into_iter()
        .map(|r| {
            let status = r.status.unwrap_or_default().trim().to_string();
            TrackingRow {
                id: r.id.unwrap_or(0),
                resi: r.resi.unwrap_or_default().trim().to_string(),
                ekspedisi: r.ekspedisi.unwrap_or_default().trim().to_string(),
                waktu_scan: r.waktu_scan.unwrap_or_default().trim().to_string(),
                tanggal: r.tanggal.unwrap_or_default().trim().to_string(),
                operator: r.operator.unwrap_or_default().trim().to_string(),
                status: if status.is_empty() {
                    "Pending".to_string()
                } else {
                    status
                },
            }
        })
        .collect())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StagingItem {
    pub resi: String,
    pub ekspedisi: String,
    pub operator: String,
    pub timestamp_ms: i64,
    pub manual_exp: String,
}

pub fn normalize_resi(raw: &str) -> String {
    raw.trim().to_uppercase()
}

/// Exact match (resi sama pernah scan) lalu prefix-learning, mirror web.
pub fn lookup_from_history(rows: &[TrackingRow], resi: &str) -> Option<String> {
    let key = resi.trim().to_uppercase();
    if key.is_empty() {
        return None;
    }
    let mut exact: Option<String> = None;
    let mut counts: Vec<(String, Vec<(String, usize)>)> = Vec::new();
    for row in rows {
        let r = row.resi.trim().to_uppercase();
        let e = row.ekspedisi.trim().to_string();
        if r.is_empty() || e.is_empty() {
            continue;
        }
        if exact.is_none() && r == key {
            exact = Some(e.clone());
        }
        let p = prefix_letters(&r);
        if p.is_empty() {
            continue;
        }
        if let Some(pos) = counts.iter().position(|(prefix, _)| *prefix == p) {
            let list = &mut counts[pos].1;
            if let Some((_, n)) = list.iter_mut().find(|(name, _)| *name == e) {
                *n += 1;
            } else {
                list.push((e, 1));
            }
        } else {
            counts.push((p, vec![(e, 1)]));
        }
    }
    if exact.is_some() {
        return exact;
    }
    let prefix = prefix_letters(&key);
    if prefix.is_empty() {
        return None;
    }
    let list = counts
        .iter()
        .find(|(p, _)| *p == prefix)
        .map(|(_, list)| list)?;
    let mut best: Option<(&str, usize)> = None;
    for (name, count) in list {
        if best.map(|(_, n)| *count > n).unwrap_or(true) {
            best = Some((name.as_str(), *count));
        }
    }
    best.map(|(name, _)| name.to_string())
}

pub fn add_staging(staging: &mut Vec<StagingItem>, item: StagingItem) -> Result<(), String> {
    let key = item.resi.trim().to_uppercase();
    if key.is_empty() {
        return Err("Nomor resi kosong.".to_string());
    }
    if staging
        .iter()
        .any(|d| d.resi.trim().to_uppercase() == key)
    {
        return Err("Resi sudah ada di staging — dilewati.".to_string());
    }
    staging.insert(0, item);
    Ok(())
}

pub fn remove_staging(staging: &mut Vec<StagingItem>, index: usize) -> Option<StagingItem> {
    if index < staging.len() {
        Some(staging.remove(index))
    } else {
        None
    }
}

pub fn filter_staging_indices(staging: &[StagingItem], query: &str) -> Vec<usize> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return (0..staging.len()).collect();
    }
    staging
        .iter()
        .enumerate()
        .filter(|(_, d)| d.resi.to_lowercase().contains(&q))
        .map(|(i, _)| i)
        .collect()
}

/// Isi ekspedisi manual untuk baris UNKNOWN yang punya nama ketik manual.
pub fn resolve_unknown_expeditions(staging: &mut [StagingItem]) {
    for item in staging {
        if item.ekspedisi == "UNKNOWN" {
            let manual = item.manual_exp.trim();
            if !manual.is_empty() {
                item.ekspedisi = manual.to_string();
            }
        }
    }
}

pub fn has_unknown(staging: &[StagingItem]) -> bool {
    staging.iter().any(|d| d.ekspedisi == "UNKNOWN")
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SubmitRow {
    pub resi: String,
    pub ekspedisi: String,
    pub waktu_scan: String,
    pub tanggal: String,
    pub operator: String,
    pub status: String,
}

/// Petakan staging ke payload `retur_tracking` (tanggal/jam dalam WIB).
pub fn build_submit_rows(staging: &[StagingItem], now: DateTime<Utc>) -> Vec<SubmitRow> {
    staging
        .iter()
        .map(|d| {
            let ts = if d.timestamp_ms > 0 {
                DateTime::<Utc>::from_timestamp_millis(d.timestamp_ms).unwrap_or(now)
            } else {
                now
            };
            let wib = ts.with_timezone(&wib_offset());
            SubmitRow {
                resi: d.resi.clone(),
                ekspedisi: d.ekspedisi.clone(),
                waktu_scan: wib.format("%H:%M:%S").to_string(),
                tanggal: wib.format("%Y-%m-%d").to_string(),
                operator: d.operator.clone(),
                status: "Pending".to_string(),
            }
        })
        .collect()
}

pub fn submit_payload(rows: &[SubmitRow]) -> Value {
    Value::Array(
        rows.iter()
            .map(|r| {
                json!({
                    "resi": r.resi,
                    "ekspedisi": r.ekspedisi,
                    "waktu_scan": r.waktu_scan,
                    "tanggal": r.tanggal,
                    "operator": r.operator,
                    "status": r.status,
                })
            })
            .collect(),
    )
}

pub fn format_timestamp_date_wib(ms: i64) -> String {
    DateTime::<Utc>::from_timestamp_millis(ms)
        .map(|dt| dt.with_timezone(&wib_offset()).format("%d/%m/%Y").to_string())
        .unwrap_or_else(|| "-".to_string())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HistoryFilter {
    #[default]
    All,
    Today,
    Days7,
    Days30,
}

impl HistoryFilter {
    pub const ALL: [HistoryFilter; 4] = [
        HistoryFilter::All,
        HistoryFilter::Today,
        HistoryFilter::Days7,
        HistoryFilter::Days30,
    ];

    pub fn key(self) -> &'static str {
        match self {
            HistoryFilter::All => "all",
            HistoryFilter::Today => "today",
            HistoryFilter::Days7 => "7days",
            HistoryFilter::Days30 => "30days",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            HistoryFilter::All => "Semua",
            HistoryFilter::Today => "Hari Ini",
            HistoryFilter::Days7 => "7 Hari",
            HistoryFilter::Days30 => "30 Hari",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HistoryItem {
    pub id: i64,
    pub resi: String,
    pub ekspedisi: String,
    pub tanggal: String,
    pub waktu: String,
    pub operator: String,
    pub status: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HistoryGroup {
    pub label: String,
    pub sort_key: String,
    pub total: usize,
    pub summary: String,
    pub items: Vec<HistoryItem>,
}

pub fn summarize_history_items(items: &[HistoryItem]) -> String {
    let pending = items.iter().filter(|it| it.status == "Pending").count();
    let mut exp_count: BTreeMap<String, usize> = BTreeMap::new();
    for it in items {
        let name = it.ekspedisi.trim();
        if !name.is_empty() {
            *exp_count.entry(name.to_string()).or_insert(0) += 1;
        }
    }
    let mut parts: Vec<String> = Vec::new();
    if pending > 0 {
        parts.push(format!("{pending} pending"));
    }
    let exp_str = exp_count
        .iter()
        .map(|(k, v)| format!("{k}:{v}"))
        .collect::<Vec<_>>()
        .join(" ");
    if !exp_str.is_empty() {
        parts.push(exp_str);
    }
    parts.join(" — ")
}

fn history_label(ymd: &str) -> Option<(String, String)> {
    let date = parse_ymd(ymd)?;
    let label = format!("{} {}", format_short_id(date), date.year());
    Some((label, date.format("%Y%m%d").to_string()))
}

/// Kelompokkan riwayat per tanggal (descending), terapkan filter periode.
pub fn group_history(rows: &[TrackingRow], filter: HistoryFilter, today: &str) -> Vec<HistoryGroup> {
    let today_date = parse_ymd(today).unwrap_or_else(|| parse_ymd(&today_wib()).unwrap_or_default());
    let today_str = today_date.format("%Y-%m-%d").to_string();
    let cutoff7 = (today_date - chrono::Duration::days(7))
        .format("%Y-%m-%d")
        .to_string();
    let cutoff30 = (today_date - chrono::Duration::days(30))
        .format("%Y-%m-%d")
        .to_string();

    let mut groups: BTreeMap<String, HistoryGroup> = BTreeMap::new();
    for row in rows {
        let resi = row.resi.trim();
        if resi.is_empty() {
            continue;
        }
        let row_date = row.tanggal.trim();
        if parse_ymd(row_date).is_none() {
            continue;
        }
        match filter {
            HistoryFilter::Today if row_date != today_str => continue,
            HistoryFilter::Days7 if row_date < cutoff7.as_str() => continue,
            HistoryFilter::Days30 if row_date < cutoff30.as_str() => continue,
            _ => {}
        }
        let Some((label, sort_key)) = history_label(row_date) else {
            continue;
        };
        let entry = groups.entry(row_date.to_string()).or_insert_with(|| HistoryGroup {
            label,
            sort_key,
            total: 0,
            summary: String::new(),
            items: Vec::new(),
        });
        entry.items.push(HistoryItem {
            id: row.id,
            resi: resi.to_string(),
            ekspedisi: row.ekspedisi.trim().to_string(),
            tanggal: row_date.to_string(),
            waktu: row.waktu_scan.trim().to_string(),
            operator: row.operator.trim().to_string(),
            status: row.status.trim().to_string(),
        });
    }
    let mut list: Vec<HistoryGroup> = groups.into_values().collect();
    list.sort_by(|a, b| b.sort_key.cmp(&a.sort_key));
    for group in &mut list {
        group.total = group.items.len();
        group.summary = summarize_history_items(&group.items);
    }
    list
}

pub fn filter_history_groups(groups: &[HistoryGroup], query: &str) -> Vec<HistoryGroup> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return groups.to_vec();
    }
    groups
        .iter()
        .filter_map(|g| {
            let items: Vec<HistoryItem> = g
                .items
                .iter()
                .filter(|it| {
                    it.resi.to_lowercase().contains(&q)
                        || it.ekspedisi.to_lowercase().contains(&q)
                        || it.operator.to_lowercase().contains(&q)
                })
                .cloned()
                .collect();
            if items.is_empty() {
                None
            } else {
                let summary = summarize_history_items(&items);
                Some(HistoryGroup {
                    label: g.label.clone(),
                    sort_key: g.sort_key.clone(),
                    total: items.len(),
                    summary,
                    items,
                })
            }
        })
        .collect()
}

pub fn pending_count(groups: &[HistoryGroup]) -> usize {
    groups
        .iter()
        .flat_map(|g| g.items.iter())
        .filter(|it| it.status == "Pending")
        .count()
}

/// Status berikutnya saat tombol Valid/Error diklik (klik ulang = Pending).
pub fn next_status(current: &str, clicked: &str) -> &'static str {
    if clicked == "Valid" {
        if current == "Valid" {
            "Pending"
        } else {
            "Valid"
        }
    } else if current == "Error" {
        "Pending"
    } else {
        "Error"
    }
}

// ---------------------------------------------------------------------------
// API Supabase REST (kontrak sama dengan web retur-track.html)
// ---------------------------------------------------------------------------

pub struct ReturApi {
    client: reqwest::Client,
    base: String,
    anon: String,
}

impl ReturApi {
    pub fn new() -> Result<Self, String> {
        Ok(Self {
            client: http_client()?,
            base: SUPABASE_URL.to_string(),
            anon: SUPABASE_ANON_KEY.to_string(),
        })
    }

    async fn request(
        &self,
        method: Method,
        path: &str,
        body: Option<Value>,
        write: bool,
        context: &str,
    ) -> Result<Value, String> {
        let url = format!(
            "{}/rest/v1/{}",
            self.base.trim_end_matches('/'),
            path.trim_start_matches('/')
        );
        let mut req = self
            .client
            .request(method.clone(), &url)
            .header("apikey", &self.anon)
            .header("Authorization", format!("Bearer {}", self.anon))
            .header("Accept", "application/json");
        if write || method != Method::GET {
            req = req
                .header("Content-Type", "application/json")
                .header("Prefer", "return=representation")
                .header("x-write-token", WRITE_TOKEN);
        }
        if let Some(payload) = body {
            req = req.json(&payload);
        }
        let resp = req.send().await.map_err(|e| friendly_error(context, &e))?;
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

    pub async fn fetch_expeditions(&self) -> Result<Vec<Expedition>, String> {
        let value = self
            .request(
                Method::GET,
                "retur_expeditions?select=nama,regex&order=nama.asc",
                None,
                false,
                "Gagal memuat daftar ekspedisi",
            )
            .await?;
        parse_expeditions(&value)
    }

    pub async fn fetch_all_tracking(&self) -> Result<Vec<TrackingRow>, String> {
        const CHUNK: usize = 1000;
        let mut all: Vec<TrackingRow> = Vec::new();
        let mut offset = 0usize;
        loop {
            let path = format!(
                "retur_tracking?select=*&order=id.desc&limit={CHUNK}&offset={offset}"
            );
            let value = self
                .request(
                    Method::GET,
                    &path,
                    None,
                    false,
                    "Gagal memuat riwayat retur",
                )
                .await?;
            let rows = parse_tracking_rows(&value)?;
            let count = rows.len();
            all.extend(rows);
            if count < CHUNK {
                break;
            }
            offset += CHUNK;
        }
        Ok(all)
    }

    pub async fn submit_batch(&self, rows: &[SubmitRow]) -> Result<(), String> {
        if rows.is_empty() {
            return Ok(());
        }
        self.request(
            Method::POST,
            "retur_tracking",
            Some(submit_payload(rows)),
            true,
            "Gagal mengirim data retur",
        )
        .await
        .map(|_| ())
    }

    pub async fn update_status(&self, id: i64, status: &str) -> Result<(), String> {
        let path = format!("retur_tracking?id=eq.{id}");
        self.request(
            Method::PATCH,
            &path,
            Some(json!({ "status": status })),
            true,
            "Gagal memperbarui status retur",
        )
        .await
        .map(|_| ())
    }
}

// ---------------------------------------------------------------------------
// UI
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
enum ReturLoad {
    Loading,
    Ready,
    Failed(String),
}

#[component]
fn HistoryGroupView(
    group: HistoryGroup,
    open: bool,
    updating: Option<i64>,
    on_toggle: EventHandler<String>,
    on_mark: EventHandler<(i64, String)>,
) -> Element {
    let label = group.label.clone();
    let mut by_operator: BTreeMap<String, Vec<HistoryItem>> = BTreeMap::new();
    for item in &group.items {
        let key = if item.operator.trim().is_empty() {
            "Tanpa Operator".to_string()
        } else {
            item.operator.clone()
        };
        by_operator.entry(key).or_default().push(item.clone());
    }
    let mut item_no = 0usize;
    let op_groups: Vec<(String, usize, Vec<HistoryItem>)> = by_operator
        .into_iter()
        .map(|(n, items)| {
            let len = items.len();
            (n, len, items)
        })
        .collect();
    rsx! {
        div { class: "card history-group",
            button {
                class: "history-toggle",
                r#type: "button",
                onclick: {
                    let label = label.clone();
                    move |_| on_toggle.call(label.clone())
                },
                span { class: "history-date", "{group.label}" }
                span { class: "history-tags",
                    span { class: "badge badge-info", "{group.total} resi" }
                    if !group.summary.is_empty() {
                        span { class: "badge badge-neutral", "{group.summary}" }
                    }
                }
                span { class: "history-arrow", if open { "▾" } else { "▸" } }
            }
            if open {
                div { class: "history-detail",
                    for (operator, op_len, items) in op_groups {
                        div { key: "{operator}", class: "history-op",
                            div { class: "history-op-header", "{operator} ({op_len})" }
                            for item in items {
                                {
                                    item_no += 1;
                                    let current_no = item_no;
                                    let id = item.id;
                                    let is_valid = item.status == "Valid";
                                    let is_error = item.status == "Error";
                                    let valid_target = next_status(&item.status, "Valid").to_string();
                                    let error_target = next_status(&item.status, "Error").to_string();
                                    let disabled = updating.is_some();
                                    let operator_label = if item.operator.is_empty() {
                                        "—".to_string()
                                    } else {
                                        item.operator.clone()
                                    };
                                    let class = if is_valid {
                                        "history-item status-valid"
                                    } else if is_error {
                                        "history-item status-error"
                                    } else {
                                        "history-item"
                                    };
                                    let valid_class = if is_valid {
                                        "btn btn-sm btn-status active"
                                    } else {
                                        "btn btn-sm btn-status"
                                    };
                                    let error_class = if is_error {
                                        "btn btn-sm btn-status active err"
                                    } else {
                                        "btn btn-sm btn-status"
                                    };
                                    rsx! {
                                        div { key: "{item.id}", class: "{class}",
                                            span { class: "item-no", "{current_no}" }
                                            span { class: "item-tanggal", "{item.tanggal}" }
                                            span { class: "item-operator", "{operator_label}" }
                                            span { class: "item-resi", "{item.resi}" }
                                            div { class: "item-actions",
                                                button {
                                                    class: "{valid_class}",
                                                    r#type: "button",
                                                    disabled,
                                                    title: "Tandai Valid",
                                                    onclick: move |_| on_mark.call((id, valid_target.clone())),
                                                    "Valid"
                                                }
                                                button {
                                                    class: "{error_class}",
                                                    r#type: "button",
                                                    disabled,
                                                    title: "Tandai Error",
                                                    onclick: move |_| on_mark.call((id, error_target.clone())),
                                                    "Error"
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

#[component]
pub fn Retur() -> Element {
    let mut config = use_signal(Vec::<Expedition>::new);
    let mut rows = use_signal(Vec::<TrackingRow>::new);
    let mut load_state = use_signal(|| ReturLoad::Loading);
    let mut reload = use_signal(|| 0u32);

    let mut operator = use_signal(|| "Salsa".to_string());
    let mut staging = use_signal(Vec::<StagingItem>::new);
    let mut scan_input = use_signal(String::new);
    let mut staging_search = use_signal(String::new);

    let mut history_filter = use_signal(|| HistoryFilter::All);
    let mut history_search = use_signal(String::new);
    let mut open_group = use_signal(|| None::<String>);

    let mut notice = use_signal(|| None::<(bool, String)>);
    let mut confirm_submit = use_signal(|| None::<usize>);
    let mut submitting = use_signal(|| false);
    let mut updating = use_signal(|| None::<i64>);

    use_effect(move || {
        let _ = reload();
        load_state.set(ReturLoad::Loading);
        spawn(async move {
            let result: Result<(Vec<Expedition>, Vec<TrackingRow>), String> = async {
                let api = ReturApi::new()?;
                let extras = api.fetch_expeditions().await?;
                let cfg = merge_expeditions(&extras);
                let list = api.fetch_all_tracking().await?;
                Ok((cfg, list))
            }
            .await;
            match result {
                Ok((cfg, list)) => {
                    config.set(cfg);
                    rows.set(list);
                    load_state.set(ReturLoad::Ready);
                }
                Err(err) => load_state.set(ReturLoad::Failed(err)),
            }
        });
    });

    let mut do_scan = move |_: ()| {
        let raw = normalize_resi(&scan_input());
        if raw.is_empty() {
            return;
        }
        scan_input.set(String::new());
        if staging
            .peek()
            .iter()
            .any(|d| d.resi.eq_ignore_ascii_case(&raw))
        {
            notice.set(Some((
                false,
                "Resi sudah ada di staging — dilewati.".to_string(),
            )));
            return;
        }
        let exp = {
            let cfg = config.read();
            match_regex(&raw, &cfg)
        }
        .or_else(|| {
            let hist = rows.read();
            lookup_from_history(&hist, &raw)
        })
        .unwrap_or_else(|| "UNKNOWN".to_string());
        let item = StagingItem {
            resi: raw,
            ekspedisi: exp,
            operator: operator(),
            timestamp_ms: Utc::now().timestamp_millis(),
            manual_exp: String::new(),
        };
        let result = add_staging(&mut staging.write(), item);
        match result {
            Ok(()) => notice.set(None),
            Err(msg) => notice.set(Some((false, msg))),
        }
    };

    let mut prepare_submit = move |_: ()| {
        if submitting() {
            return;
        }
        if staging.peek().is_empty() {
            notice.set(Some((
                false,
                "Belum ada paket di staging untuk dikirim.".to_string(),
            )));
            return;
        }
        resolve_unknown_expeditions(&mut staging.write());
        if has_unknown(&staging.peek()) {
            notice.set(Some((
                false,
                "Ada resi tanpa ekspedisi — pilih dari daftar atau ketik nama ekspedisi di baris bertanda.".to_string(),
            )));
            return;
        }
        notice.set(None);
        confirm_submit.set(Some(staging.peek().len()));
    };

    let mut send_batch = move |_: ()| {
        if submitting() {
            return;
        }
        let Some(count) = confirm_submit() else {
            return;
        };
        confirm_submit.set(None);
        submitting.set(true);
        let items = staging();
        spawn(async move {
            let result: Result<Result<Vec<TrackingRow>, String>, String> = async {
                let api = ReturApi::new()?;
                let payload = build_submit_rows(&items, Utc::now());
                api.submit_batch(&payload).await?;
                Ok(api.fetch_all_tracking().await)
            }
            .await;
            match result {
                Ok(Ok(refreshed)) => {
                    staging.set(Vec::new());
                    rows.set(refreshed);
                    notice.set(Some((
                        true,
                        format!("{count} paket terkirim — lanjut scan berikutnya."),
                    )));
                }
                Ok(Err(err)) => {
                    staging.set(Vec::new());
                    notice.set(Some((
                        true,
                        format!("{count} paket terkirim, tetapi riwayat gagal dimuat ulang: {err}"),
                    )));
                }
                Err(err) => notice.set(Some((
                    false,
                    format!("Gagal mengirim. Paket masih di staging — coba lagi. {err}"),
                ))),
            }
            submitting.set(false);
        });
    };

    let mut handle_mark = move |(id, status): (i64, String)| {
        if updating().is_some() {
            return;
        }
        updating.set(Some(id));
        spawn(async move {
            let result = match ReturApi::new() {
                Ok(api) => api.update_status(id, &status).await,
                Err(err) => Err(err),
            };
            match result {
                Ok(()) => {
                    if let Some(row) = rows.write().iter_mut().find(|r| r.id == id) {
                        row.status = status;
                    }
                    notice.set(None);
                }
                Err(err) => notice.set(Some((
                    false,
                    format!("Gagal memperbarui status. Coba lagi. {err}"),
                ))),
            }
            updating.set(None);
        });
    };

    let load_now = load_state();
    let notice_now = notice();
    let cfg_now = config();
    let st_now = staging();
    let today = today_wib();
    let all_groups = group_history(&rows(), history_filter(), &today);
    let pending_total = pending_count(&all_groups);
    let visible_groups = filter_history_groups(&all_groups, &history_search());
    let search_active = !history_search().trim().is_empty();
    let filtered_indices = filter_staging_indices(&st_now, &staging_search());
    let confirm_now = confirm_submit();
    let submitting_now = submitting();
    let updating_now = updating();

    let body: Element = match load_now {
        ReturLoad::Loading => rsx! {
            div { class: "state-panel",
                div { class: "spinner" }
                p { "Memuat konfigurasi ekspedisi dan riwayat retur..." }
            }
        },
        ReturLoad::Failed(message) => rsx! {
            div { class: "state-panel error", role: "alert",
                p { class: "state-title", "Gagal memuat data retur" }
                p { "{message}" }
                button {
                    class: "btn btn-primary",
                    r#type: "button",
                    onclick: move |_| reload.set(reload() + 1),
                    "Coba lagi"
                }
            }
        },
        ReturLoad::Ready => rsx! {
            div { class: "doc-layout",
                div { class: "doc-col",
                    div { class: "card doc-card",
                        div { class: "doc-card-title", "Scan Resi Retur" }
                        div { class: "chip-row",
                            label { class: "checkbox-row",
                                input {
                                    r#type: "radio",
                                    name: "operator",
                                    checked: operator() == "Salsa",
                                    onchange: move |_| operator.set("Salsa".to_string()),
                                }
                                "Salsa"
                            }
                            label { class: "checkbox-row",
                                input {
                                    r#type: "radio",
                                    name: "operator",
                                    checked: operator() == "Nesa",
                                    onchange: move |_| operator.set("Nesa".to_string()),
                                }
                                "Nesa"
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
                                placeholder: "Scan atau ketik nomor resi lalu Enter",
                                autofocus: true,
                                oninput: move |evt| scan_input.set(evt.value()),
                                onkeydown: move |evt| evt.stop_propagation(),
                            }
                            button {
                                class: "btn btn-primary",
                                r#type: "submit",
                                disabled: submitting_now,
                                "Tambah"
                            }
                        }
                        p { class: "m-note",
                            "Ekspedisi terdeteksi otomatis dari regex; bila tidak cocok, cek riwayat lalu pilih manual."
                        }
                    }

                    div { class: "card doc-card",
                        div { class: "doc-card-title", "Staging ({st_now.len()} Paket)" }
                        div { class: "doc-inline",
                            input {
                                class: "input",
                                r#type: "text",
                                value: "{staging_search}",
                                placeholder: "Filter nomor resi di staging...",
                                oninput: move |evt| staging_search.set(evt.value()),
                                onkeydown: move |evt| evt.stop_propagation(),
                            }
                        }
                        if st_now.is_empty() {
                            div { class: "m-empty", "Belum ada paket di staging." }
                        } else if filtered_indices.is_empty() {
                            div { class: "m-empty", "Tidak ada resi cocok dengan filter staging." }
                        } else {
                            div { class: "table-wrap",
                                table { class: "data-table",
                                    thead {
                                        tr {
                                            th { "No" }
                                            th { "Tanggal" }
                                            th { "Operator" }
                                            th { "Ekspedisi" }
                                            th { "Resi" }
                                            th { "Aksi" }
                                        }
                                    }
                                    tbody {
                                        for (pos, idx) in filtered_indices.iter().copied().enumerate() {
                                            if let Some(item) = st_now.get(idx).cloned() {
                                                {
                                                    let resi_key = item.resi.clone();
                                                    let is_unknown = item.ekspedisi == "UNKNOWN";
                                                    let row_class = if is_unknown { "staging-unknown" } else { "" };
                                                    let exp_known = cfg_now.iter().any(|c| c.name == item.ekspedisi);
                                                    let mut staging_change = staging;
                                                    let idx_exp = idx;
                                                    let mut staging_manual = staging;
                                                    let idx_manual = idx;
                                                    let mut staging_del = staging;
                                                    let idx_del = idx;
                                                    rsx! {
                                                        tr { key: "{resi_key}", class: "{row_class}",
                                                            td { "{pos + 1}" }
                                                            td { "{format_timestamp_date_wib(item.timestamp_ms)}" }
                                                            td { "{item.operator}" }
                                                            td {
                                                                div { class: "doc-inline",
                                                                    select {
                                                                        class: "select",
                                                                        value: "{item.ekspedisi}",
                                                                        onchange: move |evt| {
                                                                            if let Some(row) = staging_change.write().get_mut(idx_exp) {
                                                                                row.ekspedisi = evt.value();
                                                                            }
                                                                        },
                                                                        option { value: "UNKNOWN", "-- Pilih Ekspedisi --" }
                                                                        if is_unknown == false && !exp_known {
                                                                            option { value: "{item.ekspedisi}", "{item.ekspedisi}" }
                                                                        }
                                                                        for exp in cfg_now.iter() {
                                                                            option { key: "{exp.name}", value: "{exp.name}", "{exp.name}" }
                                                                        }
                                                                    }
                                                                    if is_unknown {
                                                                        input {
                                                                            class: "input",
                                                                            r#type: "text",
                                                                            value: "{item.manual_exp}",
                                                                            placeholder: "Nama ekspedisi manual...",
                                                                            oninput: move |evt| {
                                                                                if let Some(row) = staging_manual.write().get_mut(idx_manual) {
                                                                                    row.manual_exp = evt.value();
                                                                                }
                                                                            },
                                                                            onkeydown: move |evt| evt.stop_propagation(),
                                                                        }
                                                                    }
                                                                }
                                                            }
                                                            td { class: "resi-cell", "{item.resi}" }
                                                            td {
                                                                button {
                                                                    class: "btn btn-danger btn-sm",
                                                                    r#type: "button",
                                                                    onclick: move |_| {
                                                                        remove_staging(&mut staging_del.write(), idx_del);
                                                                    },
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
                            }
                        }
                        if let Some(count) = confirm_now {
                            div { class: "doc-notice", role: "status",
                                span { "Kirim {count} paket ke database? Data yang sudah terkirim tidak bisa dihapus dari sini." }
                                button {
                                    class: "btn btn-primary btn-sm",
                                    r#type: "button",
                                    disabled: submitting_now,
                                    onclick: move |_| send_batch(()),
                                    if submitting_now { "Mengirim..." } else { "Kirim {count} Paket" }
                                }
                                button {
                                    class: "btn btn-secondary btn-sm",
                                    r#type: "button",
                                    onclick: move |_| confirm_submit.set(None),
                                    "Batal"
                                }
                            }
                        }
                        div { class: "doc-actions",
                            button {
                                class: "btn btn-primary",
                                r#type: "button",
                                disabled: submitting_now,
                                onclick: move |_| prepare_submit(()),
                                if submitting_now { "Mengirim..." } else { "Proses Ke Database" }
                            }
                        }
                    }
                }

                div { class: "doc-col",
                    div { class: "card doc-card",
                        div { class: "doc-card-title", "Riwayat Retur" }
                        div { class: "toolbar",
                            div { class: "chip-row",
                                for f in HistoryFilter::ALL {
                                    button {
                                        key: "{f.key()}",
                                        class: if history_filter() == f { "chip active" } else { "chip" },
                                        r#type: "button",
                                        onclick: move |_| history_filter.set(f),
                                        "{f.label()}"
                                    }
                                }
                            }
                            button {
                                class: "btn btn-secondary btn-sm",
                                r#type: "button",
                                onclick: move |_| reload.set(reload() + 1),
                                "Muat ulang"
                            }
                        }
                        div { class: "doc-inline",
                            input {
                                class: "input",
                                r#type: "text",
                                value: "{history_search}",
                                placeholder: "Cari resi, ekspedisi, atau operator...",
                                oninput: move |evt| history_search.set(evt.value()),
                                onkeydown: move |evt| evt.stop_propagation(),
                            }
                        }
                        div { class: "m-note", "{pending_total} Resi Menunggu Verifikasi" }
                        if visible_groups.is_empty() {
                            div { class: "m-empty",
                                if search_active {
                                    "Tidak ada resi cocok dengan pencarian. Periksa nomor, atau hapus pencarian."
                                } else if history_filter() == HistoryFilter::All {
                                    "Belum ada retur tercatat."
                                } else {
                                    "Belum ada retur pada periode ini."
                                }
                            }
                        } else {
                            div { class: "history-list",
                                for group in visible_groups {
                                    {
                                        let label_key = group.label.clone();
                                        let is_open = search_active || open_group().as_deref() == Some(label_key.as_str());
                                        rsx! {
                                            HistoryGroupView {
                                                key: "{group.label}",
                                                group,
                                                open: is_open,
                                                updating: updating_now,
                                                on_toggle: move |clicked: String| {
                                                    if open_group().as_deref() == Some(clicked.as_str()) {
                                                        open_group.set(None);
                                                    } else {
                                                        open_group.set(Some(clicked));
                                                    }
                                                },
                                                on_mark: move |pair: (i64, String)| handle_mark(pair),
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        },
    };

    rsx! {
        div { class: "tool-doc tool-retur",
            p { class: "m-sub",
                "Terminal scanner retur: scan resi, ekspedisi terdeteksi otomatis, kirim batch ke Supabase retur_tracking, lalu verifikasi status Valid/Error di riwayat."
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

#[cfg(test)]
mod tests {
    use super::*;

    fn dt(rfc3339: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(rfc3339)
            .expect("tanggal uji valid")
            .with_timezone(&Utc)
    }

    fn item(resi: &str, exp: &str, ts: i64) -> StagingItem {
        StagingItem {
            resi: resi.to_string(),
            ekspedisi: exp.to_string(),
            operator: "Salsa".to_string(),
            timestamp_ms: ts,
            manual_exp: String::new(),
        }
    }

    fn row(id: i64, resi: &str, exp: &str, tanggal: &str, status: &str) -> TrackingRow {
        TrackingRow {
            id,
            resi: resi.to_string(),
            ekspedisi: exp.to_string(),
            waktu_scan: "10:00:00".to_string(),
            tanggal: tanggal.to_string(),
            operator: "Salsa".to_string(),
            status: status.to_string(),
        }
    }

    #[test]
    fn merge_expeditions_keeps_defaults_and_adds_extras() {
        let extras = vec![
            Expedition {
                name: "JNE".into(),
                regex: "SALAH".into(),
            },
            Expedition {
                name: "Kurir Baru".into(),
                regex: "KB".into(),
            },
            Expedition {
                name: "  ".into(),
                regex: "X".into(),
            },
        ];
        let merged = merge_expeditions(&extras);
        assert_eq!(merged.len(), EXP_DEFAULTS.len() + 1);
        assert_eq!(merged[0].name, "JNE");
        assert_eq!(merged[0].regex, "JNE");
        assert_eq!(merged.last().map(|e| e.name.as_str()), Some("Kurir Baru"));
    }

    #[test]
    fn match_regex_detects_and_skips_invalid_patterns() {
        let cfg = merge_expeditions(&[
            Expedition {
                name: "Rusak".into(),
                regex: "(".into(),
            },
            Expedition {
                name: "Kurir Baru".into(),
                regex: "KB".into(),
            },
        ]);
        assert_eq!(match_regex("JNE12345", &cfg).as_deref(), Some("JNE"));
        assert_eq!(match_regex("spx001", &cfg).as_deref(), Some("Shopee Xpress"));
        assert_eq!(match_regex("JT001", &cfg).as_deref(), Some("J&T"));
        assert_eq!(match_regex("KB999", &cfg).as_deref(), Some("Kurir Baru"));
        assert_eq!(match_regex("ZZZ999", &cfg), None);
    }

    #[test]
    fn lookup_history_prefers_exact_then_prefix_majority() {
        let rows = vec![
            row(1, "JT001", "J&T", "2026-06-01", "Pending"),
            row(2, "JT002", "J&T", "2026-06-01", "Pending"),
            row(3, "JT003", "Kurir Lain", "2026-06-01", "Pending"),
            row(4, "AB123", "Kurir AB", "2026-06-01", "Pending"),
        ];
        assert_eq!(
            lookup_from_history(&rows, "jt999").as_deref(),
            Some("J&T")
        );
        assert_eq!(
            lookup_from_history(&rows, "ab123").as_deref(),
            Some("Kurir AB")
        );
        assert_eq!(lookup_from_history(&rows, "ZZ1"), None);
        assert_eq!(lookup_from_history(&rows, ""), None);
    }

    #[test]
    fn staging_add_dedupe_remove_filter_and_manual_resolution() {
        let mut staging = Vec::new();
        assert!(add_staging(&mut staging, item("SPX001", "Shopee Xpress", 10)).is_ok());
        assert!(add_staging(&mut staging, item("jne002", "JNE", 20)).is_ok());
        assert_eq!(staging.len(), 2);
        // item terbaru di depan (unshift)
        assert_eq!(staging[0].resi, "jne002");
        // duplikat case-insensitive ditolak
        assert!(add_staging(&mut staging, item("spx001", "Shopee Xpress", 30)).is_err());
        assert!(add_staging(&mut staging, item("   ", "JNE", 30)).is_err());
        assert_eq!(staging.len(), 2);

        assert_eq!(filter_staging_indices(&staging, ""), vec![0, 1]);
        assert_eq!(filter_staging_indices(&staging, "spx"), vec![1]);
        assert!(filter_staging_indices(&staging, "tidak-ada").is_empty());

        let removed = remove_staging(&mut staging, 0).expect("hapus");
        assert_eq!(removed.resi, "jne002");
        assert_eq!(staging.len(), 1);
        assert!(remove_staging(&mut staging, 99).is_none());

        let mut manual = vec![
            item("UNK1", "UNKNOWN", 1),
            item("UNK2", "UNKNOWN", 2),
        ];
        manual[0].manual_exp = "  JNE Trucking ".into();
        assert!(has_unknown(&manual));
        resolve_unknown_expeditions(&mut manual);
        assert_eq!(manual[0].ekspedisi, "JNE Trucking");
        assert_eq!(manual[1].ekspedisi, "UNKNOWN");
        assert!(has_unknown(&manual));
    }

    #[test]
    fn submit_rows_use_wib_date_and_payload_fields() {
        // 2026-06-01 17:30:05 UTC = 2026-06-02 00:30:05 WIB
        let ts = dt("2026-06-01T17:30:05Z").timestamp_millis();
        let staging = vec![
            item("SPX001", "Shopee Xpress", ts),
            item("JNE002", "JNE", 0),
        ];
        let now = dt("2026-06-03T04:05:06Z");
        let rows = build_submit_rows(&staging, now);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].tanggal, "2026-06-02");
        assert_eq!(rows[0].waktu_scan, "00:30:05");
        assert_eq!(rows[0].operator, "Salsa");
        assert_eq!(rows[0].status, "Pending");
        // timestamp 0 memakai waktu sekarang (fallback)
        assert_eq!(rows[1].tanggal, "2026-06-03");
        assert_eq!(rows[1].waktu_scan, "11:05:06");

        let payload = submit_payload(&rows);
        assert_eq!(
            payload[0],
            json!({
                "resi": "SPX001",
                "ekspedisi": "Shopee Xpress",
                "waktu_scan": "00:30:05",
                "tanggal": "2026-06-02",
                "operator": "Salsa",
                "status": "Pending"
            })
        );
        assert_eq!(format_timestamp_date_wib(ts), "02/06/2026");
        assert_eq!(format_timestamp_date_wib(i64::MAX), "-");
    }

    #[test]
    fn parse_tracking_and_expeditions_handle_null_and_unknown_shapes() {
        let rows = parse_tracking_rows(&json!([
            { "id": 7, "resi": " JT1 ", "ekspedisi": null, "waktu_scan": null, "tanggal": "2026-06-01", "operator": null, "status": "" }
        ]))
        .expect("parse");
        assert_eq!(rows[0].id, 7);
        assert_eq!(rows[0].resi, "JT1");
        assert_eq!(rows[0].ekspedisi, "");
        assert_eq!(rows[0].status, "Pending");
        assert!(parse_tracking_rows(&json!({"bukan": "array"})).is_err());

        let exps = parse_expeditions(&json!([
            { "nama": "Kurir X", "regex": "KX" },
            { "nama": " ", "regex": "Y" },
            { "nama": null, "regex": null }
        ]))
        .expect("parse exp");
        assert_eq!(
            exps,
            vec![Expedition {
                name: "Kurir X".into(),
                regex: "KX".into()
            }]
        );
        assert!(parse_expeditions(&json!("salah")).is_err());
    }

    #[test]
    fn history_groups_filters_period_search_and_pending() {
        let rows = vec![
            row(3, "SPX003", "Shopee Xpress", "2026-09-20", "Pending"),
            row(2, "JNE002", "JNE", "2026-09-20", "Valid"),
            row(1, "JNE001", "JNE", "2026-09-01", "Pending"),
            row(0, "OLD000", "JNE", "2026-08-01", "Error"),
        ];
        let today = "2026-09-20";

        let all = group_history(&rows, HistoryFilter::All, today);
        assert_eq!(all.len(), 3);
        assert_eq!(all[0].label, "20 Sep 2026");
        assert_eq!(all[0].total, 2);
        assert_eq!(all[0].summary, "1 pending — JNE:1 Shopee Xpress:1");
        assert_eq!(all[0].items[0].resi, "SPX003");
        assert_eq!(pending_count(&all), 2);

        let today_only = group_history(&rows, HistoryFilter::Today, today);
        assert_eq!(today_only.len(), 1);
        assert_eq!(today_only[0].total, 2);

        let week = group_history(&rows, HistoryFilter::Days7, today);
        assert_eq!(week.len(), 1);
        assert_eq!(week[0].label, "20 Sep 2026");

        let month = group_history(&rows, HistoryFilter::Days30, today);
        assert_eq!(month.len(), 2);
        assert_eq!(month[1].label, "1 Sep 2026");

        let searched = filter_history_groups(&all, "shopee");
        assert_eq!(searched.len(), 1);
        assert_eq!(searched[0].total, 1);
        assert_eq!(searched[0].summary, "1 pending — Shopee Xpress:1");
        assert_eq!(filter_history_groups(&all, "jne").len(), 3);
        let jne_search = filter_history_groups(&all, "jne00");
        assert_eq!(jne_search.len(), 2);
        assert_eq!(jne_search[0].total, 1);
        assert!(filter_history_groups(&all, "tidak-ada").is_empty());
        assert_eq!(filter_history_groups(&all, "  ").len(), 3);

        // baris tanpa resi / tanggal invalid dilewati
        let bad = vec![
            row(9, "  ", "JNE", "2026-09-20", "Pending"),
            row(10, "JNE010", "JNE", "bukan-tanggal", "Pending"),
        ];
        assert!(group_history(&bad, HistoryFilter::All, today).is_empty());
    }

    #[test]
    fn next_status_toggles_back_to_pending() {
        assert_eq!(next_status("Pending", "Valid"), "Valid");
        assert_eq!(next_status("Valid", "Valid"), "Pending");
        assert_eq!(next_status("Error", "Valid"), "Valid");
        assert_eq!(next_status("Pending", "Error"), "Error");
        assert_eq!(next_status("Error", "Error"), "Pending");
        assert_eq!(next_status("Valid", "Error"), "Error");
    }
}
