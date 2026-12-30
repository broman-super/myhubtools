use std::cmp::Ordering;
use std::path::Path;

use chrono::{NaiveDate, NaiveDateTime, Timelike};
use dioxus::prelude::*;

use crate::core::date::format_short_id;
use crate::core::storage::{load_meta_csv, meta_last_csv_path, save_meta_csv};

// ---------------------------------------------------------------------------
// Logika murni (diuji unit test)
// ---------------------------------------------------------------------------

/// Parser CSV RFC-style: kutip ganda, koma di dalam kutip, kutip ter-escape, BOM, CRLF.
pub fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if in_quotes {
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    field.push('"');
                    chars.next();
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(ch);
            }
        } else if ch == '"' {
            in_quotes = true;
        } else if ch == ',' {
            row.push(std::mem::take(&mut field));
        } else if ch == '\n' || ch == '\r' {
            if ch == '\r' && chars.peek() == Some(&'\n') {
                chars.next();
            }
            row.push(std::mem::take(&mut field));
            if row.len() > 1 || !row[0].is_empty() {
                rows.push(std::mem::take(&mut row));
            } else {
                row.clear();
            }
        } else {
            field.push(ch);
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows
}

fn normalize_header(raw: &str) -> String {
    raw.to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

const ALIAS_EN: [(&str, &str); 14] = [
    ("views", "views"),
    ("reach", "reach"),
    ("likes", "likes"),
    ("comments", "comments"),
    ("shares", "shares"),
    ("saves", "saves"),
    ("follows", "follows"),
    ("publish time", "publish time"),
    ("duration (sec)", "duration (sec)"),
    ("post type", "post type"),
    ("account username", "account username"),
    ("account name", "account name"),
    ("description", "description"),
    ("permalink", "permalink"),
];

const ALIAS_ID: [(&str, &str); 25] = [
    ("tayangan", "views"),
    ("jangkauan", "reach"),
    ("suka", "likes"),
    ("komentar", "comments"),
    ("bagikan", "shares"),
    ("dibagikan", "shares"),
    ("simpan", "saves"),
    ("ikuti", "follows"),
    ("waktu publikasi", "publish time"),
    ("waktu terbit", "publish time"),
    ("waktu penerbitan", "publish time"),
    ("tanggal publikasi", "publish time"),
    ("durasi (detik)", "duration (sec)"),
    ("jenis konten", "post type"),
    ("tipe konten", "post type"),
    ("jenis unggasan", "post type"),
    ("jenis postingan", "post type"),
    ("nama pengguna akun", "account username"),
    ("nama pengguna", "account username"),
    ("nama akun", "account name"),
    ("deskripsi", "description"),
    ("tautan permanen", "permalink"),
    ("frekuensi dibagikan", "shares"),
    ("frekuensi disimpan", "saves"),
    ("mengikuti", "follows"),
];

/// Judul kolom Meta bisa bahasa Inggris atau Indonesia. Kembalikan nama kanonik.
pub fn canonical_header(raw: &str) -> String {
    let norm = normalize_header(raw);
    for (alias, canonical) in ALIAS_EN.iter().chain(ALIAS_ID.iter()) {
        if norm == *alias {
            return (*canonical).to_string();
        }
    }
    norm
}

fn is_id_header(normalized: &str) -> bool {
    ALIAS_ID.iter().any(|(alias, _)| *alias == normalized)
}

fn parse_u32(bytes: &[u8], pos: &mut usize, max_digits: usize) -> Option<u32> {
    let start = *pos;
    let mut val = 0u32;
    let mut count = 0;
    while *pos < bytes.len() && bytes[*pos].is_ascii_digit() && count < max_digits {
        val = val * 10 + u32::from(bytes[*pos] - b'0');
        *pos += 1;
        count += 1;
    }
    if *pos == start {
        None
    } else {
        Some(val)
    }
}

/// Tanggal export Meta: `M/D/Y` (Inggris) atau `D/M/Y` (Indonesia), jam boleh AM/PM.
pub fn parse_meta_datetime(raw: &str, id_mode: bool) -> Option<NaiveDateTime> {
    let bytes = raw.as_bytes();
    for start in 0..bytes.len() {
        if !bytes[start].is_ascii_digit() {
            continue;
        }
        if let Some(dt) = try_parse_datetime_at(bytes, start, id_mode) {
            return Some(dt);
        }
    }
    None
}

fn try_parse_datetime_at(bytes: &[u8], start: usize, id_mode: bool) -> Option<NaiveDateTime> {
    let mut pos = start;
    let a = parse_u32(bytes, &mut pos, 2)?;
    if *bytes.get(pos)? != b'/' {
        return None;
    }
    pos += 1;
    let b = parse_u32(bytes, &mut pos, 2)?;
    if *bytes.get(pos)? != b'/' {
        return None;
    }
    pos += 1;
    let y_raw = parse_u32(bytes, &mut pos, 4)?;
    if pos == start || (pos < bytes.len() && bytes[pos].is_ascii_digit()) {
        return None;
    }
    let ws_start = pos;
    while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
        pos += 1;
    }
    if pos == ws_start {
        return None;
    }
    let h_raw = parse_u32(bytes, &mut pos, 2)?;
    let sep = *bytes.get(pos)?;
    if sep != b':' && sep != b'.' {
        return None;
    }
    pos += 1;
    if pos + 2 > bytes.len() || !bytes[pos].is_ascii_digit() || !bytes[pos + 1].is_ascii_digit() {
        return None;
    }
    let minute = u32::from(bytes[pos] - b'0') * 10 + u32::from(bytes[pos + 1] - b'0');
    pos += 2;
    if pos < bytes.len() && bytes[pos].is_ascii_digit() {
        return None;
    }
    while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
        pos += 1;
    }
    let mut ap = "";
    if pos + 2 <= bytes.len() {
        let pair = &bytes[pos..pos + 2];
        if pair[0].eq_ignore_ascii_case(&b'a') && pair[1].eq_ignore_ascii_case(&b'm') {
            ap = "am";
        } else if pair[0].eq_ignore_ascii_case(&b'p') && pair[1].eq_ignore_ascii_case(&b'm') {
            ap = "pm";
        }
    }
    let (day, month) = if a > 12 {
        (a, b)
    } else if b > 12 {
        (b, a)
    } else if id_mode {
        (a, b)
    } else {
        (b, a)
    };
    let mut hour = h_raw;
    if ap == "pm" && hour < 12 {
        hour += 12;
    }
    if ap == "am" && hour == 12 {
        hour = 0;
    }
    let year = if y_raw < 100 { y_raw + 2000 } else { y_raw };
    let date = NaiveDate::from_ymd_opt(year as i32, month, day)?;
    date.and_hms_opt(hour, minute, 0)
}

#[derive(Clone, Debug, PartialEq)]
pub struct MetaPost {
    pub acc: String,
    pub post_type: String,
    pub caption: String,
    pub link: String,
    pub date: NaiveDateTime,
    pub duration_sec: f64,
    pub views: f64,
    pub reach: f64,
    pub likes: f64,
    pub comments: f64,
    pub shares: f64,
    pub saves: f64,
    pub follows: f64,
    pub interactions: f64,
    pub er: f64,
}

fn find_col(headers: &[String], name: &str) -> Option<usize> {
    if let Some(i) = headers.iter().position(|h| h == name) {
        return Some(i);
    }
    headers.iter().position(|h| h.starts_with(name))
}

fn cell<'a>(row: &'a [String], idx: Option<usize>) -> &'a str {
    idx.and_then(|i| row.get(i)).map(|s| s.as_str()).unwrap_or("")
}

fn num_at(row: &[String], idx: Option<usize>) -> f64 {
    cell(row, idx).trim().parse::<f64>().unwrap_or(0.0)
}

/// Ubah teks CSV export Meta menjadi daftar postingan valid.
pub fn parse_meta_csv(text: &str) -> Result<Vec<MetaPost>, String> {
    let rows = parse_csv(text);
    if rows.len() < 2 {
        return Err("File kosong.".to_string());
    }
    let normalized_raw: Vec<String> = rows[0].iter().map(|x| normalize_header(x)).collect();
    let id_mode = normalized_raw.iter().any(|x| is_id_header(x));
    let headers: Vec<String> = normalized_raw.iter().map(|x| canonical_header(x)).collect();
    let found_cols = rows[0]
        .iter()
        .map(|x| format!("\"{}\"", x.trim()))
        .collect::<Vec<_>>()
        .join(", ");
    let require = |name: &str| -> Result<usize, String> {
        find_col(&headers, name).ok_or_else(|| {
            format!(
                "Kolom \"{name}\" (atau padanan Indonesianya) tidak ditemukan. Kolom di file ini: {found_cols}"
            )
        })
    };
    let views_i = require("views")?;
    let reach_i = require("reach")?;
    let likes_i = require("likes")?;
    let date_i = require("publish time")?;

    let acc_user_i = find_col(&headers, "account username");
    let acc_name_i = find_col(&headers, "account name");
    let type_i = find_col(&headers, "post type");
    let desc_i = find_col(&headers, "description");
    let link_i = find_col(&headers, "permalink");
    let dur_i = find_col(&headers, "duration (sec)");
    let shares_i = find_col(&headers, "shares");
    let saves_i = find_col(&headers, "saves");
    let follows_i = find_col(&headers, "follows");
    let comments_i = find_col(&headers, "comments");

    let mut posts = Vec::new();
    for row in rows.iter().skip(1) {
        if row.iter().all(|c| c.trim().is_empty()) {
            continue;
        }
        let Some(date) = parse_meta_datetime(cell(row, Some(date_i)), id_mode) else {
            continue;
        };
        let acc_raw = {
            let user = cell(row, acc_user_i).trim();
            if user.is_empty() {
                cell(row, acc_name_i).trim()
            } else {
                user
            }
        };
        let acc = if acc_raw.is_empty() {
            "-".to_string()
        } else {
            acc_raw.to_string()
        };
        let type_raw = cell(row, type_i).trim();
        let post_type = if type_raw.is_empty() {
            "-".to_string()
        } else {
            type_raw.to_string()
        };
        let caption = cell(row, desc_i)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let views = num_at(row, Some(views_i));
        let reach = num_at(row, Some(reach_i));
        let likes = num_at(row, Some(likes_i));
        let comments = num_at(row, comments_i);
        let shares = num_at(row, shares_i);
        let saves = num_at(row, saves_i);
        let follows = num_at(row, follows_i);
        let interactions = likes + comments + shares + saves;
        let er = if reach != 0.0 { interactions / reach } else { 0.0 };
        posts.push(MetaPost {
            acc,
            post_type,
            caption,
            link: cell(row, link_i).trim().to_string(),
            date,
            duration_sec: num_at(row, dur_i),
            views,
            reach,
            likes,
            comments,
            shares,
            saves,
            follows,
            interactions,
            er,
        });
    }
    if posts.is_empty() {
        return Err("Tidak ada baris data.".to_string());
    }
    Ok(posts)
}

pub fn unique_accounts(posts: &[MetaPost]) -> Vec<String> {
    let mut list: Vec<String> = posts.iter().map(|p| p.acc.clone()).collect();
    list.sort();
    list.dedup();
    list
}

pub fn unique_types(posts: &[MetaPost]) -> Vec<String> {
    let mut list: Vec<String> = posts.iter().map(|p| p.post_type.clone()).collect();
    list.sort();
    list.dedup();
    list
}

pub fn filter_posts(posts: &[MetaPost], selected_accounts: &[String], type_filter: &str) -> Vec<MetaPost> {
    posts
        .iter()
        .filter(|p| {
            selected_accounts.iter().any(|a| a == &p.acc)
                && (type_filter.is_empty() || p.post_type == type_filter)
        })
        .cloned()
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortKey {
    Date,
    Acc,
    Type,
    Caption,
    Views,
    Reach,
    Likes,
    Comments,
    Shares,
    Saves,
    Follows,
    Er,
}

impl SortKey {
    pub const ALL: [SortKey; 12] = [
        SortKey::Date,
        SortKey::Acc,
        SortKey::Type,
        SortKey::Caption,
        SortKey::Views,
        SortKey::Reach,
        SortKey::Likes,
        SortKey::Comments,
        SortKey::Shares,
        SortKey::Saves,
        SortKey::Follows,
        SortKey::Er,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SortKey::Date => "Tanggal",
            SortKey::Acc => "Akun",
            SortKey::Type => "Tipe",
            SortKey::Caption => "Caption",
            SortKey::Views => "Views",
            SortKey::Reach => "Reach",
            SortKey::Likes => "Like",
            SortKey::Comments => "Komen",
            SortKey::Shares => "Share",
            SortKey::Saves => "Save",
            SortKey::Follows => "Follow",
            SortKey::Er => "ER",
        }
    }

    pub fn tooltip(self) -> &'static str {
        match self {
            SortKey::Er => "ER (Engagement Rate) = Interaksi / Jangkauan x 100% - rasio seberapa aktif audiens merespons konten",
            _ => "",
        }
    }
}

pub fn sort_posts(posts: &[MetaPost], key: SortKey, desc: bool) -> Vec<MetaPost> {
    let mut list = posts.to_vec();
    list.sort_by(|a, b| {
        let ord = match key {
            SortKey::Date => a.date.cmp(&b.date),
            SortKey::Acc => a.acc.to_lowercase().cmp(&b.acc.to_lowercase()),
            SortKey::Type => a.post_type.to_lowercase().cmp(&b.post_type.to_lowercase()),
            SortKey::Caption => a.caption.to_lowercase().cmp(&b.caption.to_lowercase()),
            SortKey::Views => a.views.partial_cmp(&b.views).unwrap_or(Ordering::Equal),
            SortKey::Reach => a.reach.partial_cmp(&b.reach).unwrap_or(Ordering::Equal),
            SortKey::Likes => a.likes.partial_cmp(&b.likes).unwrap_or(Ordering::Equal),
            SortKey::Comments => a.comments.partial_cmp(&b.comments).unwrap_or(Ordering::Equal),
            SortKey::Shares => a.shares.partial_cmp(&b.shares).unwrap_or(Ordering::Equal),
            SortKey::Saves => a.saves.partial_cmp(&b.saves).unwrap_or(Ordering::Equal),
            SortKey::Follows => a.follows.partial_cmp(&b.follows).unwrap_or(Ordering::Equal),
            SortKey::Er => a.er.partial_cmp(&b.er).unwrap_or(Ordering::Equal),
        };
        if desc {
            ord.reverse()
        } else {
            ord
        }
    });
    list
}

#[derive(Clone, Debug, PartialEq)]
pub struct Kpi {
    pub posts: usize,
    pub views: f64,
    pub reach: f64,
    pub interactions: f64,
    pub er: f64,
    pub follows: f64,
}

pub fn compute_kpis(posts: &[MetaPost]) -> Kpi {
    let sum = |f: fn(&MetaPost) -> f64| -> f64 { posts.iter().map(f).sum() };
    let views = sum(|p| p.views);
    let reach = sum(|p| p.reach);
    let interactions = sum(|p| p.interactions);
    Kpi {
        posts: posts.len(),
        views,
        reach,
        interactions,
        er: if reach != 0.0 { interactions / reach } else { 0.0 },
        follows: sum(|p| p.follows),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TypeStat {
    pub key: String,
    pub n: usize,
    pub avg_views: f64,
    pub er: f64,
}

pub fn type_stats(posts: &[MetaPost]) -> Vec<TypeStat> {
    let mut keys: Vec<String> = posts.iter().map(|p| p.post_type.clone()).collect();
    keys.sort();
    keys.dedup();
    let mut stats: Vec<TypeStat> = keys
        .into_iter()
        .map(|key| {
            let group: Vec<&MetaPost> = posts.iter().filter(|p| p.post_type == key).collect();
            let n = group.len();
            let avg_views = if n == 0 {
                0.0
            } else {
                group.iter().map(|p| p.views).sum::<f64>() / n as f64
            };
            let total_reach: f64 = group.iter().map(|p| p.reach).sum();
            let total_inter: f64 = group.iter().map(|p| p.interactions).sum();
            let er = if total_reach != 0.0 {
                total_inter / total_reach
            } else {
                0.0
            };
            TypeStat {
                key,
                n,
                avg_views,
                er,
            }
        })
        .collect();
    stats.sort_by(|a, b| {
        b.avg_views
            .partial_cmp(&a.avg_views)
            .unwrap_or(Ordering::Equal)
            .then_with(|| a.key.cmp(&b.key))
    });
    stats
}

pub const HOUR_SLOTS: [&str; 4] = [
    "Pagi (05–10)",
    "Siang (11–14)",
    "Sore (15–18)",
    "Malam (19–04)",
];

pub fn hour_slot_index(hour: u32) -> usize {
    match hour {
        5..=10 => 0,
        11..=14 => 1,
        15..=18 => 2,
        _ => 3,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct HourStat {
    pub slot: &'static str,
    pub n: usize,
    pub avg_views: f64,
}

pub fn hour_stats(posts: &[MetaPost]) -> Vec<HourStat> {
    let mut buckets: [Vec<&MetaPost>; 4] = Default::default();
    for post in posts {
        let idx = hour_slot_index(post.date.hour());
        buckets[idx].push(post);
    }
    let mut out = Vec::new();
    for (idx, group) in buckets.iter().enumerate() {
        if group.is_empty() {
            continue;
        }
        let avg_views = group.iter().map(|p| p.views).sum::<f64>() / group.len() as f64;
        out.push(HourStat {
            slot: HOUR_SLOTS[idx],
            n: group.len(),
            avg_views,
        });
    }
    out
}

pub fn fmt_int(n: f64) -> String {
    let rounded = n.round() as i64;
    let negative = rounded < 0;
    let digits = rounded.abs().to_string();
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

pub fn fmt_pct(ratio: f64) -> String {
    format!("{:.2}", ratio * 100.0).replace('.', ",") + "%"
}

pub fn fmt_ratio(ratio: f64) -> String {
    format!("{ratio:.2}").replace('.', ",")
}

pub fn fmt_date(date: NaiveDateTime) -> String {
    format_short_id(date.date())
}

/// Temuan otomatis mengikuti rumus web Meta Insight.
pub fn insights(posts: &[MetaPost]) -> Vec<String> {
    if posts.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let top = posts
        .iter()
        .max_by(|a, b| a.views.partial_cmp(&b.views).unwrap_or(Ordering::Equal));
    if let Some(top) = top {
        out.push(format!(
            "Postingan dengan Views tertinggi: {} views ({}, {}).",
            fmt_int(top.views),
            top.post_type,
            fmt_date(top.date)
        ));
    }
    let top_er = posts
        .iter()
        .filter(|p| p.reach >= 100.0)
        .max_by(|a, b| a.er.partial_cmp(&b.er).unwrap_or(Ordering::Equal));
    if let Some(top_er) = top_er {
        out.push(format!(
            "Engagement rate tertinggi: {} pada postingan {} ({}, reach {}).",
            fmt_pct(top_er.er),
            fmt_date(top_er.date),
            top_er.post_type,
            fmt_int(top_er.reach)
        ));
    }
    let types = type_stats(posts);
    if types.len() > 1 {
        if let Some(best) = types.first() {
            out.push(format!(
                "Tipe konten dengan rata-rata Views terbaik: {} ({} views per postingan dari {} postingan).",
                best.key,
                fmt_int(best.avg_views),
                best.n
            ));
        }
    }
    let kpi = compute_kpis(posts);
    let ratio = if kpi.reach != 0.0 {
        kpi.views / kpi.reach
    } else {
        0.0
    };
    out.push(format!(
        "Rata-rata satu orang melihat konten sekitar {}x (Views dibagi Reach). Semakin tinggi, semakin sering konten ditonton ulang.",
        fmt_ratio(ratio)
    ));
    if kpi.interactions != 0.0 {
        let saves: f64 = posts.iter().map(|p| p.saves).sum();
        let shares: f64 = posts.iter().map(|p| p.shares).sum();
        out.push(format!(
            "Dari semua interaksi, {} berupa Save dan {} berupa Share. Save dan Share menandakan konten dianggap berguna.",
            fmt_pct(saves / kpi.interactions),
            fmt_pct(shares / kpi.interactions)
        ));
    }
    let avg_views = kpi.views / kpi.posts as f64;
    let weak = posts.iter().filter(|p| p.views < avg_views * 0.3).count();
    if weak > 0 {
        out.push(format!(
            "{weak} postingan punya Views di bawah 30% dari rata-rata. Cek caption, visual pembuka, atau jam tayangnya."
        ));
    }
    out
}

fn read_csv_file(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("Gagal membaca file: {e}"))?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn apply_meta_text(
    text: &str,
    mut all: Signal<Vec<MetaPost>>,
    mut accounts: Signal<Vec<String>>,
    mut selected: Signal<Vec<String>>,
    mut type_filter: Signal<String>,
    mut loaded: Signal<bool>,
    mut error: Signal<Option<String>>,
    mut message: Signal<String>,
    mut has_last: Signal<bool>,
) {
    match parse_meta_csv(text) {
        Ok(posts) => {
            let accs = unique_accounts(&posts);
            accounts.set(accs.clone());
            selected.set(accs);
            type_filter.set(String::new());
            all.set(posts);
            loaded.set(true);
            error.set(None);
            match save_meta_csv(text) {
                Ok(()) => {
                    message.set(String::new());
                    has_last.set(true);
                }
                Err(e) => {
                    message.set(format!("Data dimuat, tetapi gagal menyimpan data terakhir: {e}"));
                    has_last.set(load_meta_csv().is_some());
                }
            }
        }
        Err(e) => error.set(Some(e)),
    }
}

// ---------------------------------------------------------------------------
// UI
// ---------------------------------------------------------------------------

struct HBar {
    label: String,
    pct: f64,
    value: String,
}

struct TimelineCol {
    title: String,
    views_pct: f64,
    reach_pct: f64,
}

struct StackPart {
    label: &'static str,
    value: String,
    pct: f64,
    color_var: &'static str,
}

#[component]
fn AccountChip(name: String, checked: bool, on_toggle: EventHandler<(String, bool)>) -> Element {
    rsx! {
        label { class: if checked { "acc-chip active" } else { "acc-chip" },
            input {
                r#type: "checkbox",
                checked,
                onchange: move |evt| on_toggle.call((name.clone(), evt.checked())),
                onkeydown: move |evt| evt.stop_propagation(),
            }
            "{name}"
        }
    }
}

#[component]
fn MetaTable(
    posts: Vec<MetaPost>,
    sort_key: SortKey,
    sort_desc: bool,
    on_sort: EventHandler<SortKey>,
) -> Element {
    let rows = sort_posts(&posts, sort_key, sort_desc);
    rsx! {
        div { class: "table-wrap",
            table { class: "data-table",
                thead {
                    tr {
                        for key in SortKey::ALL {
                            th {
                                key: "{key:?}",
                                class: "sortable",
                                title: "{key.tooltip()}",
                                onclick: move |_| on_sort.call(key),
                                "{key.label()}"
                                if sort_key == key {
                                    if sort_desc { " ▼" } else { " ▲" }
                                }
                            }
                        }
                    }
                }
                tbody {
                    for (i, p) in rows.iter().enumerate() {
                        tr { key: "{i}",
                            td { "{fmt_date(p.date)}" }
                            td { "{p.acc}" }
                            td { span { class: "badge badge-neutral", "{p.post_type}" } }
                            td { class: "cap-cell", title: "{p.caption}",
                                if p.caption.is_empty() { "(tanpa caption)" } else { "{p.caption}" }
                            }
                            td { class: "num", "{fmt_int(p.views)}" }
                            td { class: "num", "{fmt_int(p.reach)}" }
                            td { class: "num", "{fmt_int(p.likes)}" }
                            td { class: "num", "{fmt_int(p.comments)}" }
                            td { class: "num", "{fmt_int(p.shares)}" }
                            td { class: "num", "{fmt_int(p.saves)}" }
                            td { class: "num", "{fmt_int(p.follows)}" }
                            td { class: "num", "{fmt_pct(p.er)}" }
                        }
                    }
                }
            }
        }
    }
}

#[component]
pub fn MetaInsight() -> Element {
    let all = use_signal(Vec::<MetaPost>::new);
    let accounts = use_signal(Vec::<String>::new);
    let mut selected_accounts = use_signal(Vec::<String>::new);
    let mut type_filter = use_signal(String::new);
    let loaded = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let mut message = use_signal(String::new);
    let mut has_last = use_signal(|| meta_last_csv_path().exists());
    let mut path_input = use_signal(String::new);
    let mut paste_text = use_signal(String::new);
    let mut sort_key = use_signal(|| SortKey::Views);
    let mut sort_desc = use_signal(|| true);

    let pick_file = move |_| {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("CSV", &["csv"])
            .set_title("Pilih file CSV Meta")
            .pick_file()
        {
            match read_csv_file(&path) {
                Ok(text) => apply_meta_text(
                    &text,
                    all,
                    accounts,
                    selected_accounts,
                    type_filter,
                    loaded,
                    error,
                    message,
                    has_last,
                ),
                Err(e) => error.set(Some(e)),
            }
        }
    };

    let load_from_path = move |_| {
        let raw = path_input().trim().to_string();
        if raw.is_empty() {
            error.set(Some("Masukkan path file CSV terlebih dahulu.".to_string()));
            return;
        }
        match read_csv_file(Path::new(&raw)) {
            Ok(text) => apply_meta_text(
                &text,
                all,
                accounts,
                selected_accounts,
                type_filter,
                loaded,
                error,
                message,
                has_last,
            ),
            Err(e) => error.set(Some(e)),
        }
    };

    let load_from_paste = move |_| {
        let text = paste_text();
        if text.trim().is_empty() {
            error.set(Some("Tempel teks CSV terlebih dahulu.".to_string()));
            return;
        }
        apply_meta_text(
            &text,
            all,
            accounts,
            selected_accounts,
            type_filter,
            loaded,
            error,
            message,
            has_last,
        );
    };

    let load_sample = move |_| {
        apply_meta_text(
            SAMPLE_CSV,
            all,
            accounts,
            selected_accounts,
            type_filter,
            loaded,
            error,
            message,
            has_last,
        );
        if error().is_none() {
            message.set("Contoh data sintetis dimuat. Muat file CSV sendiri untuk analisis nyata.".to_string());
        }
    };

    let reload_last = move |_| match load_meta_csv() {
        Some(text) => apply_meta_text(
            &text,
            all,
            accounts,
            selected_accounts,
            type_filter,
            loaded,
            error,
            message,
            has_last,
        ),
        None => {
            has_last.set(false);
            error.set(Some("CSV terakhir tidak ditemukan. Pilih file CSV baru.".to_string()));
        }
    };

    let toggle_account = move |(name, checked): (String, bool)| {
        let mut list = selected_accounts.write();
        if checked {
            if !list.contains(&name) {
                list.push(name);
            }
        } else {
            list.retain(|a| a != &name);
        }
    };

    let mut set_all_accounts = move |checked: bool| {
        if checked {
            selected_accounts.set(accounts());
        } else {
            selected_accounts.set(Vec::new());
        }
    };

    let err_text = error();
    let msg_text = message();
    let posts = all();
    let accs = accounts();
    let selected = selected_accounts();
    let type_now = type_filter();
    let filtered = if loaded() {
        filter_posts(&posts, &selected, &type_now)
    } else {
        Vec::new()
    };
    let types = unique_types(&posts);
    let all_selected = !accs.is_empty() && accs.iter().all(|a| selected.contains(a));

    let results: Element = if !loaded() {
        rsx! {}
    } else if filtered.is_empty() {
        rsx! {
            div { class: "card m-empty",
                "Tidak ada postingan yang cocok dengan filter. Ubah atau hapus filter akun/tipe."
            }
        }
    } else {
        let kpi = compute_kpis(&filtered);
        let kpi_cards: Vec<(String, String, String)> = vec![
            ("Postingan".to_string(), kpi.posts.to_string(), "Jumlah unggasan yang cocok dengan filter saat ini".to_string()),
            ("Total Views".to_string(), fmt_int(kpi.views), "Tayangan: berapa kali konten ditonton/diputar (bisa berulang orang yang sama)".to_string()),
            ("Total Reach".to_string(), fmt_int(kpi.reach), "Jangkauan: jumlah akun unik yang melihat konten".to_string()),
            ("Total Interaksi".to_string(), fmt_int(kpi.interactions), "Jumlah Like + Komentar + Share + Save".to_string()),
            ("Engagement Rate".to_string(), fmt_pct(kpi.er), "ER = Interaksi / Jangkauan x 100% - persentase seberapa aktif audiens merespons konten".to_string()),
            ("Follow dari konten".to_string(), fmt_int(kpi.follows), "Pengikut baru yang datang dari konten ini".to_string()),
        ];
        let findings = insights(&filtered);
        let timeline = sort_posts(&filtered, SortKey::Date, false);
        let max_views = timeline
            .iter()
            .map(|p| p.views)
            .fold(0.0_f64, f64::max)
            .max(1.0);
        let columns: Vec<TimelineCol> = timeline
            .iter()
            .map(|p| TimelineCol {
                title: format!(
                    "{} · {}\nViews {}\nReach {}",
                    fmt_date(p.date),
                    p.post_type,
                    fmt_int(p.views),
                    fmt_int(p.reach)
                ),
                views_pct: p.views / max_views * 100.0,
                reach_pct: p.reach / max_views * 100.0,
            })
            .collect();
        let range_text = format!(
            "{} – {} · {} postingan",
            fmt_date(timeline[0].date),
            fmt_date(timeline[timeline.len() - 1].date),
            filtered.len()
        );
        let type_stat = type_stats(&filtered);
        let max_type = type_stat
            .iter()
            .map(|t| t.avg_views)
            .fold(0.0_f64, f64::max)
            .max(1.0);
        let type_bars: Vec<HBar> = type_stat
            .iter()
            .map(|t| HBar {
                label: format!("{} ({})", t.key, t.n),
                pct: t.avg_views / max_type * 100.0,
                value: fmt_int(t.avg_views),
            })
            .collect();
        let type_er_text = type_stat
            .iter()
            .map(|t| format!("{} {}", t.key, fmt_pct(t.er)))
            .collect::<Vec<_>>()
            .join(" · ");
        let hour_stat = hour_stats(&filtered);
        let max_hour = hour_stat
            .iter()
            .map(|h| h.avg_views)
            .fold(0.0_f64, f64::max)
            .max(1.0);
        let hour_bars: Vec<HBar> = hour_stat
            .iter()
            .map(|h| HBar {
                label: format!("{} ({})", h.slot, h.n),
                pct: h.avg_views / max_hour * 100.0,
                value: fmt_int(h.avg_views),
            })
            .collect();
        let tot_likes: f64 = filtered.iter().map(|p| p.likes).sum();
        let tot_comments: f64 = filtered.iter().map(|p| p.comments).sum();
        let tot_shares: f64 = filtered.iter().map(|p| p.shares).sum();
        let tot_saves: f64 = filtered.iter().map(|p| p.saves).sum();
        let tot_inter = (tot_likes + tot_comments + tot_shares + tot_saves).max(1.0);
        let stack_parts = vec![
            StackPart { label: "Likes", value: fmt_int(tot_likes), pct: tot_likes / tot_inter * 100.0, color_var: "var(--chart-like)" },
            StackPart { label: "Comments", value: fmt_int(tot_comments), pct: tot_comments / tot_inter * 100.0, color_var: "var(--chart-comment)" },
            StackPart { label: "Shares", value: fmt_int(tot_shares), pct: tot_shares / tot_inter * 100.0, color_var: "var(--chart-share)" },
            StackPart { label: "Saves", value: fmt_int(tot_saves), pct: tot_saves / tot_inter * 100.0, color_var: "var(--chart-save)" },
        ];
        let table_posts = filtered.clone();
        let header_range = range_text;
        let timeline_start = fmt_date(timeline[0].date);
        let timeline_end = fmt_date(timeline[timeline.len() - 1].date);

        rsx! {
            div { class: "m-row",
                span { class: "m-range", "{header_range}" }
            }

            div { class: "m-kpis",
                for (name, value, tip) in kpi_cards {
                    div { class: "m-kpi", title: "{tip}",
                        small { "{name}" }
                        strong { "{value}" }
                    }
                }
            }

            div { class: "card m-section",
                h3 { class: "m-section-title", "Temuan utama" }
                ul { class: "m-insights",
                    for finding in findings {
                        li { "{finding}" }
                    }
                }
            }

            div { class: "card m-section",
                h3 { class: "m-section-title", "Views dan Reach per postingan (urut tanggal terbit)" }
                div { class: "m-legend",
                    span { "Views" }
                    span { class: "reach", "Reach" }
                }
                div { class: "m-bars",
                    for (i, col) in columns.iter().enumerate() {
                        div { key: "{i}", class: "m-col", title: "{col.title}",
                            i { class: "m-bar-v", style: "height: {col.views_pct:.1}%" }
                            i { class: "m-bar-r", style: "height: {col.reach_pct:.1}%" }
                        }
                    }
                }
                div { class: "m-axis",
                    span { "{timeline_start}" }
                    span { "{timeline_end}" }
                }
            }

            div { class: "m-grid-2",
                div { class: "card m-section",
                    h3 { class: "m-section-title", "Rata-rata Views per tipe konten" }
                    for bar in type_bars {
                        div { class: "m-hbar",
                            span { class: "m-hbar-label", "{bar.label}" }
                            div { class: "m-hbar-track",
                                i { style: "width: {bar.pct:.1}%" }
                            }
                            strong { class: "m-hbar-val", "{bar.value}" }
                        }
                    }
                    div { class: "m-note", "Engagement rate: {type_er_text}" }
                }
                div { class: "card m-section",
                    h3 { class: "m-section-title", "Rata-rata Views per jam tayang" }
                    for bar in hour_bars {
                        div { class: "m-hbar",
                            span { class: "m-hbar-label", "{bar.label}" }
                            div { class: "m-hbar-track",
                                i { style: "width: {bar.pct:.1}%" }
                            }
                            strong { class: "m-hbar-val", "{bar.value}" }
                        }
                    }
                    div { class: "m-note", "Slot: Pagi 05–10, Siang 11–14, Sore 15–18, Malam 19–04 (WIB)." }
                }
            }

            div { class: "card m-section",
                h3 { class: "m-section-title", "Komposisi interaksi" }
                div { class: "m-stack",
                    for part in stack_parts.iter() {
                        i { style: "width: {part.pct:.1}%; background: {part.color_var}" }
                    }
                }
                div { class: "m-chips",
                    for part in stack_parts.iter() {
                        span {
                            i { class: "m-dot", style: "background: {part.color_var}" }
                            "{part.label} "
                            b { "{part.value}" }
                        }
                    }
                }
            }

            div { class: "card m-section",
                h3 { class: "m-section-title",
                    "Semua postingan "
                    span { class: "m-section-hint", "(klik judul kolom untuk mengurutkan)" }
                }
                MetaTable {
                    posts: table_posts,
                    sort_key: sort_key(),
                    sort_desc: sort_desc(),
                    on_sort: move |key: SortKey| {
                        if sort_key() == key {
                            sort_desc.set(!sort_desc());
                        } else {
                            sort_key.set(key);
                            sort_desc.set(matches!(key, SortKey::Date | SortKey::Acc | SortKey::Type | SortKey::Caption) == false);
                        }
                    },
                }
            }
        }
    };

    rsx! {
        div { class: "tool-meta",
            div { class: "card m-import",
                h3 { class: "m-section-title", "Impor CSV" }
                p { class: "m-sub",
                    "CSV ekspor Meta (Facebook/Instagram) diproses di komputer ini dan tidak dikirim ke jaringan."
                }
                div { class: "m-import-actions",
                    button { class: "btn btn-primary", r#type: "button", onclick: pick_file, "Pilih file CSV" }
                    button { class: "btn btn-secondary", r#type: "button", onclick: load_sample, "Muat contoh CSV" }
                    if has_last() {
                        button { class: "btn btn-secondary", r#type: "button", onclick: reload_last, "Muat ulang data terakhir" }
                    }
                }
                div { class: "m-import-row",
                    input {
                        class: "input",
                        r#type: "text",
                        value: "{path_input}",
                        placeholder: "Atau tempel path file, contoh: C:\\Users\\Nama\\Downloads\\meta.csv",
                        oninput: move |evt| path_input.set(evt.value()),
                        onkeydown: move |evt| evt.stop_propagation(),
                    }
                    button { class: "btn btn-secondary", r#type: "button", onclick: load_from_path, "Muat dari path" }
                }
                label { class: "field",
                    span { class: "field-label", "Atau tempel teks CSV" }
                    textarea {
                        class: "textarea m-paste",
                        value: "{paste_text}",
                        placeholder: "Tempel isi CSV Meta di sini (baris pertama = judul kolom)",
                        oninput: move |evt| paste_text.set(evt.value()),
                        onkeydown: move |evt| evt.stop_propagation(),
                    }
                }
                div { class: "m-import-actions",
                    button { class: "btn btn-secondary", r#type: "button", onclick: load_from_paste, "Proses teks CSV" }
                    span { class: "m-hint", "Kolom wajib: views, reach, likes, publish time (bahasa Inggris atau Indonesia)." }
                }
                if let Some(err) = err_text {
                    div { class: "m-error", role: "alert", "{err}" }
                }
                if !msg_text.is_empty() {
                    div { class: "m-info", "{msg_text}" }
                }
                if loaded() {
                    div { class: "m-filters",
                        div { class: "m-filter-row",
                            span { class: "m-filter-label", "Akun" }
                            div { class: "m-accs",
                                label { class: "acc-chip",
                                    input {
                                        r#type: "checkbox",
                                        checked: all_selected,
                                        onchange: move |evt| set_all_accounts(evt.checked()),
                                        onkeydown: move |evt| evt.stop_propagation(),
                                    }
                                    "Semua"
                                }
                                for acc in accs.iter() {
                                    AccountChip {
                                        key: "{acc}",
                                        name: acc.clone(),
                                        checked: selected.contains(acc),
                                        on_toggle: toggle_account,
                                    }
                                }
                            }
                        }
                        div { class: "m-filter-row",
                            span { class: "m-filter-label", "Tipe" }
                            select {
                                class: "select m-type-select",
                                value: "{type_now}",
                                onchange: move |evt| type_filter.set(evt.value()),
                                option { value: "", "Semua tipe" }
                                for t in types.iter() {
                                    option { key: "{t}", value: "{t}", "{t}" }
                                }
                            }
                        }
                    }
                }
            }
            {results}
        }
    }
}

/// CSV sintetis untuk tombol "Muat contoh CSV" (bukan data asli).
const SAMPLE_CSV: &str = "Account username,Post type,Description,Permalink,Publish time,Views,Reach,Likes,Comments,Shares,Saves,Follows,Duration (sec)\n\
@reynahub,Reel,Promo diskon akhir pekan,https://contoh.id/1,9/20/2026 09:15,12400,8200,640,48,72,210,35,18\n\
@reynahub,Reel,Tips memilih produk,https://contoh.id/2,9/21/2026 20:10,9800,6100,510,36,55,180,28,22\n\
@reynahub,Feed,Foto katalog baru,https://contoh.id/3,9/22/2026 12:30,2300,1900,120,9,14,22,6,0\n\
@reynahub,Story,Tanya jawab cepat,https://contoh.id/4,9/23/2026 16:45,1500,1300,64,18,10,8,2,0\n\
@reynahub,Reel,Tutorial singkat,https://contoh.id/5,9/24/2026 21:05,15600,9400,820,64,95,260,44,25\n\
@reynahub,Feed,Testimoni pelanggan,https://contoh.id/6,9/25/2026 08:20,3100,2500,175,14,20,45,9,0\n\
@reynahub,Carousel,Checklist harian,https://contoh.id/7,9/26/2026 13:40,4200,3300,240,18,32,88,12,0\n\
@reynahub,Reel,Dibalik layar gudang,https://contoh.id/8,9/27/2026 19:50,7200,5200,430,29,61,140,21,16\n\
@reynahub,Story,Info pengiriman,https://contoh.id/9,9/28/2026 07:30,1100,950,40,6,12,5,1,0\n\
@reynahub,Feed,Produk terlaris bulan ini,https://contoh.id/10,9/29/2026 14:15,5600,4100,310,22,38,96,15,0\n\
@reynahub,Reel,Ulasan jujur,https://contoh.id/11,9/30/2026 22:00,4100,3000,260,21,33,74,11,20\n\
@reynahub,Reel,Behind the scenes,https://contoh.id/12,10/1/2026 10:05,8800,5900,470,33,58,160,26,15\n";

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Datelike;

    #[test]
    fn sample_csv_parses_and_produces_all_visual_sections() {
        let posts = parse_meta_csv(SAMPLE_CSV).expect("contoh CSV valid");
        assert_eq!(posts.len(), 12);
        assert!(unique_types(&posts).len() >= 3);
        assert_eq!(hour_stats(&posts).len(), 4);
        let kpi = compute_kpis(&posts);
        assert!(kpi.views > 0.0 && kpi.interactions > 0.0);
        assert!(insights(&posts).len() >= 4);
    }

    fn sample_csv() -> &'static str {
        "Account username,Post type,Description,Permalink,Publish time,Views,Reach,Likes,Comments,Shares,Saves,Follows,Duration (sec)\n\
         @toko,Reel,\"Promo, \"\"diskon\"\" besar\",https://contoh.id/a,9/20/2026 09:15,1000,500,60,10,5,25,4,12\n\
         @toko,Feed,Foto biasa,https://contoh.id/b,9/21/2026 20:00,50,40,2,0,0,0,0,0\n"
    }

    #[test]
    fn parse_csv_handles_quotes_commas_crlf_and_bom() {
        let text = "\u{feff}a,b,c\r\n\"x, y\",\"kutip \"\"dalam\"\"\",z\r\n";
        let rows = parse_csv(text);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0], vec!["a", "b", "c"]);
        assert_eq!(rows[1], vec!["x, y", "kutip \"dalam\"", "z"]);
    }

    #[test]
    fn alias_headers_map_english_and_indonesian() {
        assert_eq!(canonical_header("  Publish   Time "), "publish time");
        assert_eq!(canonical_header("Tayangan"), "views");
        assert_eq!(canonical_header("Waktu Publikasi"), "publish time");
        assert_eq!(canonical_header("Jenis Konten"), "post type");
        assert_eq!(canonical_header("Nama Pengguna Akun"), "account username");
        assert_eq!(canonical_header("kolom_lain"), "kolom_lain");
    }

    #[test]
    fn date_parsing_supports_english_indonesian_and_ampm() {
        let en = parse_meta_datetime("9/20/2026 14:30", false).expect("tanggal en");
        assert_eq!(en, NaiveDate::from_ymd_opt(2026, 9, 20).unwrap().and_hms_opt(14, 30, 0).unwrap());

        let id = parse_meta_datetime("20/09/2026 14.30", true).expect("tanggal id");
        assert_eq!(id, NaiveDate::from_ymd_opt(2026, 9, 20).unwrap().and_hms_opt(14, 30, 0).unwrap());

        let ambiguous_en = parse_meta_datetime("9/8/2026 2:05 PM", false).expect("ambigu en");
        assert_eq!(ambiguous_en, NaiveDate::from_ymd_opt(2026, 9, 8).unwrap().and_hms_opt(14, 5, 0).unwrap());

        let ambiguous_id = parse_meta_datetime("9/8/2026 2:05 am", true).expect("ambigu id");
        assert_eq!(ambiguous_id, NaiveDate::from_ymd_opt(2026, 8, 9).unwrap().and_hms_opt(2, 5, 0).unwrap());

        let big_day = parse_meta_datetime("20/9/2026 08:00", false).expect("hari > 12");
        assert_eq!(big_day, NaiveDate::from_ymd_opt(2026, 9, 20).unwrap().and_hms_opt(8, 0, 0).unwrap());

        let midnight = parse_meta_datetime("9/20/2026 12:00 am", false).expect("tengah malam");
        assert_eq!(midnight.hour(), 0);
        let noon = parse_meta_datetime("9/20/2026 12:00 pm", false).expect("siang");
        assert_eq!(noon.hour(), 12);

        assert!(parse_meta_datetime("bukan tanggal", false).is_none());
        assert!(parse_meta_datetime("2/30/2026 10:00", false).is_none());
        assert!(parse_meta_datetime("9/20/2026", false).is_none());
    }

    #[test]
    fn parse_meta_csv_reads_english_columns_and_computes_derived_fields() {
        let posts = parse_meta_csv(sample_csv()).expect("csv valid");
        assert_eq!(posts.len(), 2);
        assert_eq!(posts[0].acc, "@toko");
        assert_eq!(posts[0].caption, "Promo, \"diskon\" besar");
        assert_eq!(posts[0].interactions, 60.0 + 10.0 + 5.0 + 25.0);
        assert_eq!(posts[0].er, 100.0 / 500.0);
        assert_eq!(posts[1].post_type, "Feed");
        assert_eq!(posts[1].date.hour(), 20);
    }

    #[test]
    fn parse_meta_csv_supports_indonesian_aliases_and_minimal_columns() {
        let id_csv = "Tayangan,Jangkauan,Suka,Waktu Publikasi,Nama Akun,Jenis Konten\n\
                      120,100,10,20/09/2026 10:00,@akun,Video\n\
                      80,0,0,tanggal rusak,@akun,Video\n";
        let posts = parse_meta_csv(id_csv).expect("csv id valid");
        assert_eq!(posts.len(), 1);
        assert_eq!(posts[0].acc, "@akun");
        assert_eq!(posts[0].post_type, "Video");
        assert_eq!(posts[0].views, 120.0);
        assert_eq!(posts[0].er, 0.1);

        let minimal = "views,reach,likes,publish time\n10,5,1,9/20/2026 10:00\n";
        let posts_min = parse_meta_csv(minimal).expect("kolom minimal");
        assert_eq!(posts_min.len(), 1);
        assert_eq!(posts_min[0].acc, "-");
        assert_eq!(posts_min[0].post_type, "-");
        assert_eq!(posts_min[0].comments, 0.0);
    }

    #[test]
    fn parse_meta_csv_reports_missing_required_column_with_found_headers() {
        let err = parse_meta_csv("views,reach,likes\n1,2,3\n").expect_err("harus error");
        assert!(err.contains("publish time"));
        assert!(err.contains("\"views\""));
        assert_eq!(parse_meta_csv("views,reach,likes,publish time").expect_err("kosong"), "File kosong.");
    }

    #[test]
    fn kpi_and_statistics_match_web_formulas() {
        let posts = parse_meta_csv(sample_csv()).expect("csv valid");
        let kpi = compute_kpis(&posts);
        assert_eq!(kpi.posts, 2);
        assert_eq!(kpi.views, 1050.0);
        assert_eq!(kpi.reach, 540.0);
        assert_eq!(kpi.interactions, 102.0);
        assert_eq!(kpi.er, 102.0 / 540.0);
        assert_eq!(kpi.follows, 4.0);

        let types = type_stats(&posts);
        assert_eq!(types.len(), 2);
        assert_eq!(types[0].key, "Reel");
        assert_eq!(types[0].avg_views, 1000.0);
        assert_eq!(types[0].er, 100.0 / 500.0);
        assert_eq!(types[1].avg_views, 50.0);

        let hours = hour_stats(&posts);
        assert_eq!(hours.len(), 2);
        assert_eq!(hours[0].slot, HOUR_SLOTS[0]);
        assert_eq!(hours[0].avg_views, 1000.0);
        assert_eq!(hours[1].slot, HOUR_SLOTS[3]);
        assert_eq!(hours[1].avg_views, 50.0);
        assert_eq!(hour_slot_index(4), 3);
        assert_eq!(hour_slot_index(5), 0);
        assert_eq!(hour_slot_index(14), 1);
        assert_eq!(hour_slot_index(18), 2);
        assert_eq!(hour_slot_index(19), 3);
    }

    #[test]
    fn insights_include_expected_findings_and_skip_top_er_below_100_reach() {
        let posts = parse_meta_csv(sample_csv()).expect("csv valid");
        let list = insights(&posts);
        assert!(list[0].contains("1.000 views"));
        assert!(list.iter().any(|s| s.contains("20,00%") && s.contains("reach 500")));
        assert!(list.iter().any(|s| s.contains("Tipe konten dengan rata-rata Views terbaik: Reel")));
        assert!(list.iter().any(|s| s.contains("1,94x")));
        assert!(list.iter().any(|s| s.contains("24,51%") && s.contains("4,90%")));

        let mut low = posts.clone();
        low[0].reach = 99.0;
        low[0].er = 10.0;
        let list_low = insights(&low);
        assert!(!list_low.iter().any(|s| s.contains("Engagement rate tertinggi")));
    }

    #[test]
    fn filtering_sorting_and_formatting_work() {
        let posts = parse_meta_csv(sample_csv()).expect("csv valid");
        let filtered = filter_posts(&posts, &["@toko".to_string()], "Reel");
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].views, 1000.0);
        assert!(filter_posts(&posts, &[], "").is_empty());

        let asc = sort_posts(&posts, SortKey::Views, false);
        assert_eq!(asc[0].views, 50.0);
        let desc = sort_posts(&posts, SortKey::Views, true);
        assert_eq!(desc[0].views, 1000.0);
        let by_date = sort_posts(&posts, SortKey::Date, true);
        assert_eq!(by_date[0].date.day(), 21);

        assert_eq!(unique_accounts(&posts), vec!["@toko".to_string()]);
        assert_eq!(unique_types(&posts), vec!["Feed".to_string(), "Reel".to_string()]);
        assert_eq!(fmt_int(1234567.4), "1.234.567");
        assert_eq!(fmt_int(999.6), "1.000");
        assert_eq!(fmt_pct(0.1234), "12,34%");
        assert_eq!(fmt_ratio(1.9439), "1,94");
        assert_eq!(fmt_date(posts[0].date), "20 Sep");
    }
}
