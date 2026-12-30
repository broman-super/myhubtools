use dioxus::prelude::*;
use serde_json::{json, Value};

use crate::config::{PLANNER_GAS_URL, WRITE_TOKEN};
use crate::core::date::{parse_ymd, today_wib, wib_offset};
use crate::core::http::{friendly_error, http_client, status_error};

pub const DEFAULT_TASK_COLOR: &str = "#6366f1";
pub const DEFAULT_EVENT_COLOR: &str = "#14b8a6";
pub const DEFAULT_REMINDER_COLOR: &str = "#f59e0b";
pub const CHANNEL_TAGS: [&str; 6] = ["Instagram", "Whatsapp", "Tiktok", "Shopee", "Web", "Event"];

// ---------------------------------------------------------------------------
// Logika murni (diuji unit test)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ItemKind {
    Task,
    Campaign,
    Event,
    Reminder,
}

impl ItemKind {
    pub fn key(self) -> &'static str {
        match self {
            ItemKind::Task => "task",
            ItemKind::Campaign => "campaign",
            ItemKind::Event => "event",
            ItemKind::Reminder => "reminder",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ItemKind::Task => "Task",
            ItemKind::Campaign => "Campaign",
            ItemKind::Event => "Event",
            ItemKind::Reminder => "Reminder",
        }
    }

    pub fn badge_class(self) -> &'static str {
        match self {
            ItemKind::Task => "badge badge-info",
            ItemKind::Campaign => "badge badge-purple",
            ItemKind::Event => "badge badge-success",
            ItemKind::Reminder => "badge badge-warning",
        }
    }

    fn sheet_order(self) -> u8 {
        match self {
            ItemKind::Campaign => 0,
            ItemKind::Event => 1,
            ItemKind::Task => 2,
            ItemKind::Reminder => 3,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlannerItem {
    pub id: String,
    pub kind: ItemKind,
    pub title: String,
    pub date: String,
    pub enddate: String,
    pub description: String,
    pub priority: String,
    pub tag: String,
    pub color: String,
    pub status: String,
    pub done: bool,
    pub penyelenggara: String,
    pub subtasks: Option<String>,
    pub urutan: Option<i64>,
}

impl PlannerItem {
    pub fn effective_end(&self) -> &str {
        if self.enddate.trim().is_empty() {
            self.date.as_str()
        } else {
            self.enddate.as_str()
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlannerData {
    pub items: Vec<PlannerItem>,
}

/// Kolom tanggal dari Sheets biasanya ISO; samakan ke `YYYY-MM-DD` zona WIB.
pub fn norm_date(raw: &str) -> String {
    let s = raw.trim();
    if s.is_empty() {
        return String::new();
    }
    if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(s) {
        return dt.with_timezone(&wib_offset()).format("%Y-%m-%d").to_string();
    }
    if s.len() > 10 && s.as_bytes().get(10) == Some(&b'T') {
        return s[..10].to_string();
    }
    if s.len() == 10 && parse_ymd(s).is_some() {
        return s.to_string();
    }
    s.to_string()
}

fn value_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.trim().to_string(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        _ => String::new(),
    }
}

fn text_of(item: &Value, key: &str) -> String {
    item.get(key).map(value_text).unwrap_or_default()
}

fn first_text(item: &Value, keys: &[&str]) -> String {
    for key in keys {
        let value = text_of(item, key);
        if !value.is_empty() {
            return value;
        }
    }
    String::new()
}

fn bool_of(item: &Value, key: &str) -> bool {
    match item.get(key) {
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_i64().unwrap_or(0) != 0,
        Some(Value::String(s)) => {
            let v = s.trim().to_lowercase();
            v == "true" || v == "1" || v == "ya"
        }
        _ => false,
    }
}

fn i64_of(item: &Value, key: &str) -> Option<i64> {
    match item.get(key) {
        Some(Value::Number(n)) => n.as_i64(),
        Some(Value::String(s)) => s.trim().parse::<i64>().ok(),
        _ => None,
    }
}

fn subtasks_of(item: &Value) -> Option<String> {
    match item.get("subtasks") {
        Some(Value::Array(_)) => serde_json::to_string(&item["subtasks"]).ok(),
        Some(Value::String(s)) if !s.trim().is_empty() => Some(s.trim().to_string()),
        _ => None,
    }
}

/// Normalisasi warna data lama (sama seperti `normColor` web).
pub fn norm_color(raw: &str, fallback: &str) -> String {
    let c = raw.trim();
    if c.is_empty() {
        return fallback.to_string();
    }
    let mapped = match c {
        "var(--platform-ig)" => "#a855f7",
        "var(--platform-wa)" => "#22c55e",
        "var(--platform-tt)" => "#ec4899",
        "var(--platform-sp)" => "#f97316",
        "var(--platform-wb)" => "#3b82f6",
        "var(--platform-evt)" => "#06b6d4",
        "var(--platform-other)" => "#64748b",
        other => other,
    };
    let bytes = mapped.as_bytes();
    if bytes.len() == 7 && bytes[0] == b'#' && bytes[1..].iter().all(|b| b.is_ascii_hexdigit()) {
        mapped.to_string()
    } else {
        fallback.to_string()
    }
}

/// Deteksi campaign dari bentuk baris sheet (mirror `isCampaignLike` web).
pub fn is_campaign_like(item: &Value) -> bool {
    let tipe = first_text(item, &["type", "tipe", "kategori"]).to_lowercase();
    if tipe == "campaign" {
        return true;
    }
    let tag = text_of(item, "tag");
    if CHANNEL_TAGS.iter().any(|c| *c == tag) {
        return true;
    }
    let title = first_text(item, &["title", "nama"]);
    let trimmed = title.trim_start();
    let mut parts = trimmed.splitn(2, '|');
    let prefix = parts.next().unwrap_or("").trim().to_uppercase();
    let rest = parts.next().unwrap_or("").trim();
    !rest.is_empty()
        && matches!(
            prefix.as_str(),
            "IG" | "WA" | "TT" | "SP" | "WB" | "WEB" | "EV" | "EVT"
        )
}

fn norm_priority(raw: &str) -> String {
    match raw.trim().to_lowercase().as_str() {
        "high" => "high".to_string(),
        "low" => "low".to_string(),
        _ => "medium".to_string(),
    }
}

/// Event/campaign/reminder yang tanggal akhirnya sudah lewat dianggap selesai (tanpa menulis sheet).
pub fn is_auto_overdue(kind: ItemKind, enddate: &str, date: &str, today: &str) -> bool {
    if kind == ItemKind::Task {
        return false;
    }
    let end = {
        let e = enddate.trim();
        if e.is_empty() { date.trim() } else { e }
    };
    let end = if end.len() >= 10 { &end[..10] } else { end };
    !end.is_empty() && end < today
}

pub fn effective_done(item: &PlannerItem, today: &str) -> bool {
    item.done || is_auto_overdue(item.kind, &item.enddate, &item.date, today)
}

pub fn apply_auto(mut item: PlannerItem, today: &str) -> PlannerItem {
    if !item.done && is_auto_overdue(item.kind, &item.enddate, &item.date, today) {
        item.done = true;
        item.status = "Selesai".to_string();
    }
    item
}

fn normalize_task_row(item: &Value, forced_kind: Option<ItemKind>, today: &str) -> Option<PlannerItem> {
    if !item.is_object() {
        return None;
    }
    let id = text_of(item, "id");
    let title = first_text(item, &["title", "nama"]);
    let date_raw = first_text(item, &["date", "mulai", "tanggal"]);
    if id.is_empty() && title.is_empty() && date_raw.is_empty() {
        return None;
    }
    let kind = forced_kind.unwrap_or_else(|| {
        if is_campaign_like(item) {
            ItemKind::Campaign
        } else {
            ItemKind::Task
        }
    });
    let fallback = DEFAULT_TASK_COLOR;
    let mut row = PlannerItem {
        id,
        kind,
        title,
        date: norm_date(&date_raw),
        enddate: norm_date(&first_text(item, &["enddate", "endDate", "selesai"])),
        description: first_text(item, &["deskripsi", "description"]),
        priority: norm_priority(&text_of(item, "priority")),
        tag: text_of(item, "tag"),
        color: norm_color(&text_of(item, "color"), &norm_color(&text_of(item, "warna"), fallback)),
        status: text_of(item, "status"),
        done: bool_of(item, "done"),
        penyelenggara: text_of(item, "penyelenggara"),
        subtasks: subtasks_of(item),
        urutan: i64_of(item, "urutan"),
    };
    if row.enddate.is_empty() {
        row.enddate = row.date.clone();
    }
    Some(apply_auto(row, today))
}

fn normalize_calendar_row(item: &Value, kind: ItemKind, today: &str) -> Option<PlannerItem> {
    if !item.is_object() {
        return None;
    }
    let id = text_of(item, "id");
    let title = first_text(item, &["nama", "title"]);
    let date_raw = first_text(item, &["mulai", "date"]);
    if id.is_empty() && title.is_empty() && date_raw.is_empty() {
        return None;
    }
    let fallback = match kind {
        ItemKind::Event => DEFAULT_EVENT_COLOR,
        ItemKind::Reminder => DEFAULT_REMINDER_COLOR,
        _ => DEFAULT_TASK_COLOR,
    };
    let status = text_of(item, "status");
    let done = status == "Selesai";
    let row = PlannerItem {
        id,
        kind,
        title,
        date: norm_date(&date_raw),
        enddate: norm_date(&first_text(item, &["selesai", "enddate", "endDate"])),
        description: first_text(item, &["deskripsi", "description"]),
        priority: "medium".to_string(),
        tag: String::new(),
        color: norm_color(&text_of(item, "warna"), &norm_color(&text_of(item, "color"), fallback)),
        status,
        done,
        penyelenggara: text_of(item, "penyelenggara"),
        subtasks: subtasks_of(item),
        urutan: None,
    };
    Some(apply_auto(row, today))
}

fn array_of<'a>(obj: &'a Value, key: &str) -> &'a [Value] {
    obj.get(key)
        .and_then(|v| v.as_array())
        .map(|v| v.as_slice())
        .unwrap_or(&[])
}

/// Respons `POST {action:"getCalendarData"}`: `{success, result:{tasks,campaigns,events,reminders}}`.
pub fn parse_calendar_response(value: &Value, today: &str) -> Result<PlannerData, String> {
    if value.get("success").and_then(|v| v.as_bool()) == Some(false) {
        let msg = first_text(value, &["message", "msg"]);
        return Err(if msg.is_empty() {
            "Gagal memuat data kalender.".to_string()
        } else {
            msg
        });
    }
    let result = value
        .get("result")
        .filter(|v| v.is_object())
        .ok_or_else(|| "Respons server tidak dikenali (result kosong).".to_string())?;
    let mut items = Vec::new();
    for row in array_of(result, "tasks") {
        if let Some(t) = normalize_task_row(row, Some(ItemKind::Task), today) {
            items.push(t);
        }
    }
    for row in array_of(result, "campaigns") {
        if let Some(t) = normalize_task_row(row, Some(ItemKind::Campaign), today) {
            items.push(t);
        }
    }
    for row in array_of(result, "events") {
        if let Some(t) = normalize_calendar_row(row, ItemKind::Event, today) {
            items.push(t);
        }
    }
    for row in array_of(result, "reminders") {
        if let Some(t) = normalize_calendar_row(row, ItemKind::Reminder, today) {
            items.push(t);
        }
    }
    Ok(PlannerData { items })
}

/// Fallback `GET ?action=getTasks` yang mengembalikan array baris Tasks.
pub fn parse_get_tasks_response(value: &Value, today: &str) -> Result<PlannerData, String> {
    if value.get("success").and_then(|v| v.as_bool()) == Some(false) {
        let msg = first_text(value, &["message", "msg"]);
        return Err(if msg.is_empty() {
            "Gagal memuat task.".to_string()
        } else {
            msg
        });
    }
    let rows = value
        .as_array()
        .ok_or_else(|| "Respons daftar task tidak dikenali.".to_string())?;
    let mut items = Vec::new();
    for row in rows {
        if let Some(t) = normalize_task_row(row, None, today) {
            items.push(t);
        }
    }
    Ok(PlannerData { items })
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlannerFilter {
    pub q: String,
    pub kind: Option<ItemKind>,
    /// `pending`, `done`, atau selain itu semua.
    pub status: String,
    pub from: String,
    pub to: String,
}

pub fn filter_items<'a>(
    items: &'a [PlannerItem],
    filter: &PlannerFilter,
    today: &str,
) -> Vec<&'a PlannerItem> {
    let q = filter.q.trim().to_lowercase();
    let from = filter.from.trim();
    let to = filter.to.trim();
    let mut out: Vec<&PlannerItem> = items
        .iter()
        .filter(|item| {
            if let Some(kind) = filter.kind {
                if item.kind != kind {
                    return false;
                }
            }
            let done = effective_done(item, today);
            if filter.status == "pending" && done {
                return false;
            }
            if filter.status == "done" && !done {
                return false;
            }
            if !q.is_empty() {
                let hay = format!(
                    "{} {} {}",
                    item.title.to_lowercase(),
                    item.description.to_lowercase(),
                    item.tag.to_lowercase()
                );
                if !hay.contains(&q) {
                    return false;
                }
            }
            if !from.is_empty() || !to.is_empty() {
                let start = if item.date.is_empty() { "" } else { item.date.as_str() };
                let end = item.effective_end();
                if start.is_empty() {
                    return false;
                }
                if !from.is_empty() && end < from {
                    return false;
                }
                if !to.is_empty() && start > to {
                    return false;
                }
            }
            true
        })
        .collect();
    sort_items(&mut out);
    out
}

pub fn sort_items(items: &mut [&PlannerItem]) {
    items.sort_by(|a, b| {
        let a_empty = a.date.is_empty();
        let b_empty = b.date.is_empty();
        a_empty
            .cmp(&b_empty)
            .then_with(|| a.date.cmp(&b.date))
            .then_with(|| a.kind.sheet_order().cmp(&b.kind.sheet_order()))
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
            .then_with(|| a.id.cmp(&b.id))
    });
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlannerSummary {
    pub tasks: usize,
    pub campaigns: usize,
    pub events: usize,
    pub reminders: usize,
    pub done: usize,
    pub pending: usize,
    pub overdue: usize,
}

pub fn summarize(items: &[PlannerItem], today: &str) -> PlannerSummary {
    let mut sum = PlannerSummary::default();
    for item in items {
        match item.kind {
            ItemKind::Task => sum.tasks += 1,
            ItemKind::Campaign => sum.campaigns += 1,
            ItemKind::Event => sum.events += 1,
            ItemKind::Reminder => sum.reminders += 1,
        }
        let done = effective_done(item, today);
        if done {
            sum.done += 1;
        } else {
            sum.pending += 1;
            let end = item.effective_end();
            if !end.is_empty() && end < today {
                sum.overdue += 1;
            }
        }
    }
    sum
}

pub fn validate_task_fields(title: &str, date: &str, enddate: &str) -> Result<(), String> {
    if title.trim().is_empty() {
        return Err("Judul task wajib diisi.".to_string());
    }
    let start = parse_ymd(date).ok_or_else(|| "Tanggal mulai tidak valid (YYYY-MM-DD).".to_string())?;
    if !enddate.trim().is_empty() {
        let end = parse_ymd(enddate).ok_or_else(|| "Tanggal berakhir tidak valid (YYYY-MM-DD).".to_string())?;
        if end < start {
            return Err("Tanggal berakhir tidak boleh lebih awal dari tanggal mulai.".to_string());
        }
    }
    Ok(())
}

/// Payload `saveTask` mengikuti field yang dikirim web (kunci lowercase tanpa underscore,
/// dengan alias Inggris & Indonesia yang dibaca header sheet di backend).
pub fn build_task_payload(item: &PlannerItem, is_new: bool) -> Value {
    let kind_key = match item.kind {
        ItemKind::Campaign => "campaign",
        _ => "task",
    };
    let id = if item.id.trim().is_empty() {
        format!("T{}", chrono::Utc::now().timestamp_millis())
    } else {
        item.id.trim().to_string()
    };
    let priority = norm_priority(&item.priority);
    let color = if item.color.trim().is_empty() {
        DEFAULT_TASK_COLOR.to_string()
    } else {
        item.color.trim().to_string()
    };
    let mut data = json!({
        "id": id,
        "title": item.title.trim(),
        "type": kind_key,
        "description": item.description.trim(),
        "date": item.date.trim(),
        "enddate": item.enddate.trim(),
        "priority": priority,
        "tag": item.tag.trim(),
        "color": color,
        "done": item.done,
        "nama": item.title.trim(),
        "mulai": item.date.trim(),
        "selesai": item.enddate.trim(),
        "deskripsi": item.description.trim(),
        "warna": color,
        "tipe": kind_key,
    });
    if let Some(sub) = item.subtasks.as_ref().filter(|s| !s.trim().is_empty()) {
        data["subtasks"] = Value::String(sub.trim().to_string());
    }
    if is_new {
        data["urutan"] = json!(-1);
    }
    data
}

pub fn write_envelope(action: &str, data: Value) -> Value {
    json!({
        "action": action,
        "data": data,
        "token": WRITE_TOKEN,
    })
}

pub fn delete_request(item: &PlannerItem) -> (&'static str, Value) {
    let action = match item.kind {
        ItemKind::Task | ItemKind::Campaign => "deleteTask",
        ItemKind::Event | ItemKind::Reminder => "deleteCalendarItem",
    };
    let data = json!({
        "id": item.id,
        "type": item.kind.key(),
    });
    (action, data)
}

/// Balasan GAS: `success: false` menjadi error dengan `message`/`msg`.
pub fn gas_response(value: Value, context: &str) -> Result<Value, String> {
    if value.get("success").and_then(|v| v.as_bool()) == Some(false) {
        let msg = first_text(&value, &["message", "msg"]);
        return Err(if msg.is_empty() {
            context.to_string()
        } else {
            msg
        });
    }
    Ok(value)
}

// ---------------------------------------------------------------------------
// Klien GAS
// ---------------------------------------------------------------------------

pub struct PlannerApi {
    client: reqwest::Client,
    url: String,
}

impl PlannerApi {
    pub fn new() -> Result<Self, String> {
        Ok(Self {
            client: http_client()?,
            url: PLANNER_GAS_URL.to_string(),
        })
    }

    async fn post_json(&self, body: Value, context: &str) -> Result<Value, String> {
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

    async fn get_tasks_fallback(&self, context: &str) -> Result<Value, String> {
        let url = format!("{}?action=getTasks", self.url);
        let resp = self
            .client
            .get(&url)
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
        serde_json::from_str(&text).map_err(|_| format!("{context} - respons server tidak dapat dibaca."))
    }

    pub async fn fetch_calendar(&self) -> Result<PlannerData, String> {
        let today = today_wib();
        match self
            .post_json(json!({ "action": "getCalendarData", "data": null }), "Gagal memuat kalender")
            .await
        {
            Ok(value) => parse_calendar_response(&value, &today),
            Err(primary_err) => match self.get_tasks_fallback("Gagal memuat task").await {
                Ok(value) => parse_get_tasks_response(&value, &today),
                Err(_) => Err(primary_err),
            },
        }
    }

    pub async fn save_task(&self, item: &PlannerItem, is_new: bool) -> Result<(), String> {
        let body = write_envelope("saveTask", build_task_payload(item, is_new));
        self.post_json(body, "Gagal menyimpan task").await.map(|_| ())
    }

    pub async fn delete_item(&self, item: &PlannerItem) -> Result<(), String> {
        let (action, data) = delete_request(item);
        let body = write_envelope(action, data);
        self.post_json(body, "Gagal menghapus agenda").await.map(|_| ())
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
struct PlannerSignals {
    state: Signal<LoadState>,
    items: Signal<Vec<PlannerItem>>,
    q: Signal<String>,
    f_type: Signal<String>,
    f_status: Signal<String>,
    f_from: Signal<String>,
    f_to: Signal<String>,
    edit_id: Signal<Option<String>>,
    form_title: Signal<String>,
    form_date: Signal<String>,
    form_enddate: Signal<String>,
    form_priority: Signal<String>,
    form_tag: Signal<String>,
    form_desc: Signal<String>,
    form_done: Signal<bool>,
    saving: Signal<bool>,
    form_error: Signal<Option<String>>,
    notice: Signal<Option<(bool, String)>>,
    delete_id: Signal<Option<String>>,
    delete_kind: Signal<ItemKind>,
    deleting: Signal<bool>,
    toggling: Signal<Option<String>>,
}

impl PlannerSignals {
    fn reset_form(mut self) {
        self.edit_id.set(None);
        self.form_title.set(String::new());
        self.form_date.set(String::new());
        self.form_enddate.set(String::new());
        self.form_priority.set("medium".to_string());
        self.form_tag.set(String::new());
        self.form_desc.set(String::new());
        self.form_done.set(false);
        self.form_error.set(None);
    }
}

fn load_data(mut s: PlannerSignals) {
    s.state.set(LoadState::Loading);
    spawn(async move {
        let result = match PlannerApi::new() {
            Ok(api) => api.fetch_calendar().await,
            Err(err) => Err(err),
        };
        match result {
            Ok(data) => {
                s.items.set(data.items);
                s.state.set(LoadState::Ready);
            }
            Err(err) => s.state.set(LoadState::Failed(err)),
        }
    });
}

fn submit_task(mut s: PlannerSignals) {
    if (s.saving)() {
        return;
    }
    let title = (s.form_title)().trim().to_string();
    let date = (s.form_date)().trim().to_string();
    let enddate = (s.form_enddate)().trim().to_string();
    if let Err(err) = validate_task_fields(&title, &date, &enddate) {
        s.form_error.set(Some(err));
        return;
    }
    let existing_id = (s.edit_id)();
    let is_new = existing_id.is_none();
    let existing = existing_id.as_ref().and_then(|id| {
        (s.items)().into_iter().find(|x| &x.id == id)
    });
    let priority = norm_priority(&(s.form_priority)());
    let tag = (s.form_tag)().trim().to_string();
    let description = (s.form_desc)().trim().to_string();
    let done_now = (s.form_done)();
    let item = if let Some(mut base) = existing {
        base.title = title;
        base.date = date.clone();
        base.enddate = if enddate.is_empty() { date } else { enddate };
        base.priority = priority;
        base.tag = tag;
        base.description = description;
        base.done = done_now;
        base
    } else {
        let kind = ItemKind::Task;
        PlannerItem {
            id: String::new(),
            kind,
            title,
            date: date.clone(),
            enddate: if enddate.is_empty() { date } else { enddate },
            description,
            priority,
            tag,
            color: DEFAULT_TASK_COLOR.to_string(),
            status: String::new(),
            done: done_now,
            penyelenggara: String::new(),
            subtasks: None,
            urutan: None,
        }
    };
    s.form_error.set(None);
    s.notice.set(None);
    s.saving.set(true);
    let payload_item = item.clone();
    spawn(async move {
        let result = match PlannerApi::new() {
            Ok(api) => api.save_task(&payload_item, is_new).await,
            Err(err) => Err(err),
        };
        s.saving.set(false);
        match result {
            Ok(()) => {
                s.reset_form();
                s.notice.set(Some((
                    true,
                    if is_new {
                        "Task berhasil ditambahkan.".to_string()
                    } else {
                        "Task berhasil diperbarui.".to_string()
                    },
                )));
                load_data(s);
            }
            Err(err) => s.form_error.set(Some(err)),
        }
    });
}

fn start_edit(mut s: PlannerSignals, item: &PlannerItem) {
    if !matches!(item.kind, ItemKind::Task | ItemKind::Campaign) {
        return;
    }
    let today = today_wib();
    s.edit_id.set(Some(item.id.clone()));
    s.form_title.set(item.title.clone());
    s.form_date.set(item.date.clone());
    s.form_enddate.set(item.enddate.clone());
    s.form_priority.set(norm_priority(&item.priority));
    s.form_tag.set(item.tag.clone());
    s.form_desc.set(item.description.clone());
    s.form_done.set(effective_done(item, &today));
    s.form_error.set(None);
    s.notice.set(None);
}

fn toggle_done(mut s: PlannerSignals, id: String) {
    if (s.toggling)().is_some() {
        return;
    }
    let items = (s.items)();
    let Some(original) = items.iter().find(|x| x.id == id).cloned() else {
        return;
    };
    if !matches!(original.kind, ItemKind::Task | ItemKind::Campaign) {
        return;
    }
    let today = today_wib();
    if is_auto_overdue(original.kind, &original.enddate, &original.date, &today) {
        s.notice.set(Some((
            false,
            "Tanggal agenda sudah lewat dan otomatis dianggap selesai.".to_string(),
        )));
        return;
    }
    let mut updated = original.clone();
    updated.done = !original.done;
    let next: Vec<PlannerItem> = items
        .into_iter()
        .map(|x| if x.id == id { updated.clone() } else { x })
        .collect();
    s.items.set(next);
    s.toggling.set(Some(id.clone()));
    let payload_item = updated.clone();
    spawn(async move {
        let result = match PlannerApi::new() {
            Ok(api) => api.save_task(&payload_item, false).await,
            Err(err) => Err(err),
        };
        let current = (s.toggling)();
        if current.as_deref() == Some(id.as_str()) {
            s.toggling.set(None);
        }
        if let Err(err) = result {
            let now = (s.items)();
            let rolled: Vec<PlannerItem> = now
                .into_iter()
                .map(|x| if x.id == id { original.clone() } else { x })
                .collect();
            s.items.set(rolled);
            s.notice.set(Some((false, format!("Gagal mengubah status: {err}"))));
        }
    });
}

fn ask_delete(mut s: PlannerSignals, item: &PlannerItem) {
    s.delete_id.set(Some(item.id.clone()));
    s.delete_kind.set(item.kind);
    s.notice.set(None);
}

fn perform_delete(mut s: PlannerSignals) {
    if (s.deleting)() {
        return;
    }
    let (Some(id), kind) = ((s.delete_id)(), (s.delete_kind)()) else {
        return;
    };
    let item = (s.items)()
        .into_iter()
        .find(|x| x.id == id)
        .unwrap_or(PlannerItem {
            id,
            kind,
            title: String::new(),
            date: String::new(),
            enddate: String::new(),
            description: String::new(),
            priority: "medium".to_string(),
            tag: String::new(),
            color: DEFAULT_TASK_COLOR.to_string(),
            status: String::new(),
            done: false,
            penyelenggara: String::new(),
            subtasks: None,
            urutan: None,
        });
    s.deleting.set(true);
    spawn(async move {
        let result = match PlannerApi::new() {
            Ok(api) => api.delete_item(&item).await,
            Err(err) => Err(err),
        };
        s.deleting.set(false);
        s.delete_id.set(None);
        match result {
            Ok(()) => {
                if (s.edit_id)().as_deref() == Some(item.id.as_str()) {
                    s.reset_form();
                }
                s.notice.set(Some((true, "Agenda berhasil dihapus.".to_string())));
                load_data(s);
            }
            Err(err) => s.notice.set(Some((false, err))),
        }
    });
}

fn priority_label(priority: &str) -> &'static str {
    match priority {
        "high" => "Tinggi",
        "low" => "Rendah",
        _ => "Sedang",
    }
}

fn priority_badge_class(priority: &str) -> &'static str {
    match priority {
        "high" => "badge badge-danger",
        "low" => "badge badge-neutral",
        _ => "badge badge-info",
    }
}

#[component]
pub fn TaskSpace() -> Element {
    let mut s = PlannerSignals {
        state: use_signal(|| LoadState::Loading),
        items: use_signal(Vec::<PlannerItem>::new),
        q: use_signal(String::new),
        f_type: use_signal(|| "semua".to_string()),
        f_status: use_signal(|| "semua".to_string()),
        f_from: use_signal(String::new),
        f_to: use_signal(String::new),
        edit_id: use_signal(|| None::<String>),
        form_title: use_signal(String::new),
        form_date: use_signal(|| today_wib()),
        form_enddate: use_signal(|| today_wib()),
        form_priority: use_signal(|| "medium".to_string()),
        form_tag: use_signal(String::new),
        form_desc: use_signal(String::new),
        form_done: use_signal(|| false),
        saving: use_signal(|| false),
        form_error: use_signal(|| None::<String>),
        notice: use_signal(|| None::<(bool, String)>),
        delete_id: use_signal(|| None::<String>),
        delete_kind: use_signal(|| ItemKind::Task),
        deleting: use_signal(|| false),
        toggling: use_signal(|| None::<String>),
    };

    use_effect(move || load_data(s));

    let state_now = (s.state)();
    let items_now = (s.items)();
    let today = today_wib();
    let kind_filter = match (s.f_type)().as_str() {
        "task" => Some(ItemKind::Task),
        "campaign" => Some(ItemKind::Campaign),
        "event" => Some(ItemKind::Event),
        "reminder" => Some(ItemKind::Reminder),
        _ => None,
    };
    let filter = PlannerFilter {
        q: (s.q)(),
        kind: kind_filter,
        status: (s.f_status)(),
        from: (s.f_from)(),
        to: (s.f_to)(),
    };
    let filtered = filter_items(&items_now, &filter, &today);
    let summary = summarize(&items_now, &today);
    let q_now = (s.q)();
    let f_type_now = (s.f_type)();
    let f_status_now = (s.f_status)();
    let edit_now = (s.edit_id)();
    let saving_now = (s.saving)();
    let form_error_now = (s.form_error)();
    let notice_now = (s.notice)();
    let delete_id_now = (s.delete_id)();
    let deleting_now = (s.deleting)();
    let toggling_now = (s.toggling)();
    let form_done_now = (s.form_done)();
    let form_priority_now = (s.form_priority)();

    rsx! {
        div { class: "tool-doc tool-planner",
            div { class: "card doc-card",
                div { class: "doc-actions",
                    div { style: "flex:1; min-width:200px;",
                        div { class: "activity-name", "TaskSpace Planner" }
                        p { class: "m-note",
                            "Agenda tim dari Google Sheets lewat GAS yang sama dengan web (task, campaign, event, reminder)."
                        }
                    }
                    button { class: "btn btn-secondary btn-sm", r#type: "button",
                        onclick: move |_| load_data(s), "Muat ulang" }
                }
            }

            if let Some((ok, text)) = notice_now {
                div { class: if ok { "doc-notice ok" } else { "doc-notice err" }, role: if ok { "status" } else { "alert" },
                    span { "{text}" }
                    button { class: "btn btn-ghost btn-sm", r#type: "button", onclick: move |_| s.notice.set(None), "Tutup" }
                }
            }

            div { class: "summary-grid",
                div { class: "card summary-card",
                    div { class: "summary-label", "Task" }
                    div { class: "summary-value", "{summary.tasks}" }
                }
                div { class: "card summary-card",
                    div { class: "summary-label", "Campaign" }
                    div { class: "summary-value", "{summary.campaigns}" }
                }
                div { class: "card summary-card",
                    div { class: "summary-label", "Event" }
                    div { class: "summary-value", "{summary.events}" }
                }
                div { class: "card summary-card",
                    div { class: "summary-label", "Reminder" }
                    div { class: "summary-value", "{summary.reminders}" }
                }
                div { class: "card summary-card",
                    div { class: "summary-label", "Tertunda" }
                    div { class: "summary-value", "{summary.pending}" }
                }
                div { class: "card summary-card",
                    div { class: "summary-label", "Selesai" }
                    div { class: "summary-value", "{summary.done}" }
                }
                div { class: "card summary-card",
                    div { class: "summary-label", "Terlambat" }
                    div { class: "summary-value", "{summary.overdue}" }
                }
            }

            div { class: "doc-layout",
                div { class: "doc-col",
                    div { class: "card doc-card",
                        h3 { class: "doc-card-title",
                            if edit_now.is_some() { "Ubah Task" } else { "Tambah Task" }
                        }
                        label { class: "field", span { class: "field-label", "Judul *" }
                            input { class: "input", r#type: "text", value: "{s.form_title}",
                                placeholder: "Contoh: Cek stok gudang",
                                oninput: move |evt| s.form_title.set(evt.value()),
                                onkeydown: move |evt| evt.stop_propagation() }
                        }
                        div { class: "field-row",
                            label { class: "field", span { class: "field-label", "Tanggal Mulai *" }
                                input { class: "input", r#type: "date", value: "{s.form_date}",
                                    oninput: move |evt| s.form_date.set(evt.value()),
                                    onkeydown: move |evt| evt.stop_propagation() }
                            }
                            label { class: "field", span { class: "field-label", "Tanggal Berakhir" }
                                input { class: "input", r#type: "date", value: "{s.form_enddate}",
                                    oninput: move |evt| s.form_enddate.set(evt.value()),
                                    onkeydown: move |evt| evt.stop_propagation() }
                            }
                        }
                        div { class: "field-row",
                            label { class: "field", span { class: "field-label", "Prioritas" }
                                select { class: "select", value: "{form_priority_now}",
                                    onchange: move |evt| s.form_priority.set(evt.value()),
                                    option { value: "high", "Tinggi" }
                                    option { value: "medium", "Sedang" }
                                    option { value: "low", "Rendah" }
                                }
                            }
                            label { class: "field", span { class: "field-label", "Tag" }
                                input { class: "input", r#type: "text", value: "{s.form_tag}",
                                    placeholder: "Contoh: Marketing",
                                    oninput: move |evt| s.form_tag.set(evt.value()),
                                    onkeydown: move |evt| evt.stop_propagation() }
                            }
                        }
                        label { class: "field", span { class: "field-label", "Deskripsi" }
                            textarea { class: "textarea", value: "{s.form_desc}",
                                placeholder: "Keterangan tambahan (opsional)",
                                oninput: move |evt| s.form_desc.set(evt.value()),
                                onkeydown: move |evt| evt.stop_propagation() }
                        }
                        label { class: "checkbox-row",
                            input { r#type: "checkbox", checked: form_done_now,
                                onchange: move |evt| s.form_done.set(evt.checked()) }
                            span { "Tandai selesai" }
                        }
                        if let Some(err) = form_error_now {
                            div { class: "doc-notice err", role: "alert", span { "{err}" } }
                        }
                        div { class: "doc-actions",
                            button { class: "btn btn-primary", r#type: "button", disabled: saving_now,
                                onclick: move |_| submit_task(s),
                                if saving_now {
                                    "Menyimpan..."
                                } else if edit_now.is_some() {
                                    "Simpan Perubahan"
                                } else {
                                    "Simpan Task"
                                }
                            }
                            if edit_now.is_some() {
                                button { class: "btn btn-secondary", r#type: "button", disabled: saving_now,
                                    onclick: move |_| s.reset_form(), "Batal Ubah" }
                            }
                        }
                        p { class: "m-note",
                            "Hanya Task yang dapat ditambah/diubah di desktop. Event dan Reminder dapat dilihat dan dihapus."
                        }
                    }
                }

                div { class: "doc-col",
                    div { class: "card doc-card",
                        h3 { class: "doc-card-title", "Agenda" }
                        div { class: "activity-filter",
                            label { class: "field", span { class: "field-label", "Cari" }
                                input { class: "input", r#type: "text", value: "{q_now}",
                                    placeholder: "Judul, deskripsi, atau tag",
                                    oninput: move |evt| s.q.set(evt.value()),
                                    onkeydown: move |evt| evt.stop_propagation() }
                            }
                            label { class: "field", span { class: "field-label", "Tipe" }
                                select { class: "select", value: "{f_type_now}",
                                    onchange: move |evt| s.f_type.set(evt.value()),
                                    option { value: "semua", "Semua Tipe" }
                                    option { value: "task", "Task" }
                                    option { value: "campaign", "Campaign" }
                                    option { value: "event", "Event" }
                                    option { value: "reminder", "Reminder" }
                                }
                            }
                            label { class: "field", span { class: "field-label", "Status" }
                                select { class: "select", value: "{f_status_now}",
                                    onchange: move |evt| s.f_status.set(evt.value()),
                                    option { value: "semua", "Semua" }
                                    option { value: "pending", "Tertunda" }
                                    option { value: "done", "Selesai" }
                                }
                            }
                        }
                        div { class: "field-row",
                            label { class: "field", span { class: "field-label", "Dari Tanggal" }
                                input { class: "input", r#type: "date", value: "{s.f_from}",
                                    oninput: move |evt| s.f_from.set(evt.value()),
                                    onkeydown: move |evt| evt.stop_propagation() }
                            }
                            label { class: "field", span { class: "field-label", "Sampai Tanggal" }
                                input { class: "input", r#type: "date", value: "{s.f_to}",
                                    oninput: move |evt| s.f_to.set(evt.value()),
                                    onkeydown: move |evt| evt.stop_propagation() }
                            }
                        }

                        if delete_id_now.is_some() {
                            div { class: "doc-notice err", role: "alert",
                                span { "Yakin ingin menghapus agenda ini? Tindakan ini langsung menghapus baris di Google Sheets." }
                                button { class: "btn btn-secondary btn-sm", r#type: "button", disabled: deleting_now,
                                    onclick: move |_| s.delete_id.set(None), "Batal" }
                                button { class: "btn btn-danger btn-sm", r#type: "button", disabled: deleting_now,
                                    onclick: move |_| perform_delete(s),
                                    if deleting_now { "Menghapus..." } else { "Hapus" }
                                }
                            }
                        }

                        match state_now {
                            LoadState::Loading => rsx! {
                                div { class: "state-panel", div { class: "spinner" } p { "Memuat data kalender..." } }
                            },
                            LoadState::Failed(message) => rsx! {
                                div { class: "state-panel error", role: "alert",
                                    p { class: "state-title", "Gagal memuat TaskSpace" }
                                    p { "{message}" }
                                    button { class: "btn btn-primary btn-sm", r#type: "button",
                                        onclick: move |_| load_data(s), "Coba lagi" }
                                }
                            },
                            LoadState::Ready => {
                                if filtered.is_empty() {
                                    rsx! {
                                        div { class: "m-empty",
                                            if items_now.is_empty() {
                                                "Belum ada agenda di kalender."
                                            } else {
                                                "Tidak ada agenda yang cocok dengan filter."
                                            }
                                        }
                                    }
                                } else {
                                    let count = filtered.len();
                                    rsx! {
                                        p { class: "m-note", "{count} agenda ditampilkan, diurutkan berdasarkan tanggal." }
                                        div { class: "activity-list",
                                            for (idx, item) in filtered.iter().enumerate() {
                                                {
                                                    let item = (*item).clone();
                                                    let item_key = if item.id.is_empty() {
                                                        format!("idx-{idx}")
                                                    } else {
                                                        format!("{}-{}-{idx}", item.kind.key(), item.id)
                                                    };
                                                    let done = effective_done(&item, &today);
                                                    let overdue = !done
                                                        && !item.effective_end().is_empty()
                                                        && item.effective_end() < today.as_str();
                                                    let editable = matches!(item.kind, ItemKind::Task | ItemKind::Campaign);
                                                    let auto_overdue = is_auto_overdue(
                                                        item.kind,
                                                        &item.enddate,
                                                        &item.date,
                                                        &today,
                                                    );
                                                    let range = if !item.enddate.is_empty() && item.enddate != item.date {
                                                        format!("{} → {}", if item.date.is_empty() { "-" } else { &item.date }, item.enddate)
                                                    } else if item.date.is_empty() {
                                                        "Tanpa tanggal".to_string()
                                                    } else {
                                                        item.date.clone()
                                                    };
                                                    let item_edit = item.clone();
                                                    let item_toggle = item.clone();
                                                    let item_del = item.clone();
                                                    let is_toggling = toggling_now.as_deref() == Some(item.id.as_str());
                                                    rsx! {
                                                        div { key: "{item_key}", class: "activity-item",
                                                            div { class: "activity-item-top",
                                                                span { class: "activity-date", "{range}" }
                                                                span { class: item.kind.badge_class(), "{item.kind.label()}" }
                                                                if editable {
                                                                    span { class: priority_badge_class(&item.priority), "{priority_label(&item.priority)}" }
                                                                }
                                                                if done {
                                                                    span { class: "badge badge-success", "Selesai" }
                                                                } else if overdue {
                                                                    span { class: "badge badge-danger", "Terlambat" }
                                                                } else {
                                                                    span { class: "badge badge-warning", "Tertunda" }
                                                                }
                                                                if !item.tag.is_empty() {
                                                                    span { class: "badge badge-neutral", "#{item.tag}" }
                                                                }
                                                            }
                                                            p { class: "activity-desc", "{item.title}" }
                                                            if !item.description.is_empty() {
                                                                p { class: "m-note", "{item.description}" }
                                                            }
                                                            if !item.penyelenggara.is_empty() {
                                                                p { class: "m-note", "Penyelenggara: {item.penyelenggara}" }
                                                            }
                                                            div { class: "doc-actions",
                                                                if editable {
                                                                    button { class: "btn btn-secondary btn-sm", r#type: "button",
                                                                        disabled: is_toggling || auto_overdue,
                                                                        onclick: move |_| {
                                                                            let id = item_toggle.id.clone();
                                                                            toggle_done(s, id);
                                                                        },
                                                                        if is_toggling {
                                                                            "Menyimpan..."
                                                                        } else if done {
                                                                            "Buka Kembali"
                                                                        } else {
                                                                            "Tandai Selesai"
                                                                        }
                                                                    }
                                                                    button { class: "btn btn-secondary btn-sm", r#type: "button",
                                                                        onclick: move |_| start_edit(s, &item_edit), "Ubah" }
                                                                }
                                                                button { class: "btn btn-ghost btn-sm danger-text", r#type: "button",
                                                                    onclick: move |_| ask_delete(s, &item_del), "Hapus" }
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
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str, kind: ItemKind, title: &str, date: &str, enddate: &str) -> PlannerItem {
        PlannerItem {
            id: id.to_string(),
            kind,
            title: title.to_string(),
            date: date.to_string(),
            enddate: enddate.to_string(),
            description: String::new(),
            priority: "medium".to_string(),
            tag: String::new(),
            color: DEFAULT_TASK_COLOR.to_string(),
            status: String::new(),
            done: false,
            penyelenggara: String::new(),
            subtasks: None,
            urutan: None,
        }
    }

    #[test]
    fn norm_date_handles_sheets_iso_and_wib() {
        assert_eq!(norm_date("2026-12-30T17:00:00.000Z"), "2026-12-31");
        assert_eq!(norm_date("2026-12-30T00:00:00"), "2026-12-30");
        assert_eq!(norm_date("2026-12-30"), "2026-12-30");
        assert_eq!(norm_date(""), "");
    }

    #[test]
    fn parses_calendar_response_aliases_campaigns_and_auto_complete() {
        let value = json!({
            "success": true,
            "result": {
                "tasks": [
                    {
                        "id": "T1", "nama": "Cek stok", "mulai": "2026-12-30",
                        "selesai": "2026-12-31", "deskripsi": "Gudang", "priority": "high",
                        "tag": "Gudang", "done": "TRUE", "warna": "var(--platform-ig)"
                    },
                    "baris rusak",
                    {}
                ],
                "campaigns": [
                    { "id": "C1", "title": "IG | Promo", "date": "2026-12-25", "enddate": "2026-12-29" }
                ],
                "events": [
                    { "id": "E1", "nama": "Bazar", "mulai": "2026-12-20T10:00:00", "selesai": "2026-12-21", "penyelenggara": "Tim" },
                    { "id": "E2", "nama": "Rapat", "mulai": "2026-12-31", "selesai": "2026-12-31", "status": "Selesai" }
                ],
                "reminders": [
                    { "id": "R1", "nama": "Bayar vendor", "mulai": "2026-12-30", "status": "" },
                    { "id": "R2", "nama": "Laporan", "mulai": "2026-12-27", "status": "" }
                ]
            }
        });
        let data = parse_calendar_response(&value, "2026-12-30").expect("respons valid");
        assert_eq!(data.items.len(), 6);
        let task = data.items.iter().find(|x| x.id == "T1").expect("task");
        assert_eq!(task.kind, ItemKind::Task);
        assert_eq!(task.title, "Cek stok");
        assert_eq!(task.enddate, "2026-12-31");
        assert_eq!(task.description, "Gudang");
        assert_eq!(task.color, "#a855f7");
        assert!(task.done);
        let camp = data.items.iter().find(|x| x.id == "C1").expect("campaign");
        assert_eq!(camp.kind, ItemKind::Campaign);
        assert!(camp.done, "campaign lewat tanggal auto selesai");
        assert_eq!(camp.status, "Selesai");
        let ev = data.items.iter().find(|x| x.id == "E1").expect("event");
        assert_eq!(ev.date, "2026-12-20");
        assert_eq!(ev.penyelenggara, "Tim");
        assert_eq!(ev.color, DEFAULT_EVENT_COLOR);
        assert!(ev.done);
        let pending_ev = data.items.iter().find(|x| x.id == "E2").expect("event 2");
        assert!(pending_ev.done);
        assert_eq!(pending_ev.status, "Selesai");
        let rem_pending = data.items.iter().find(|x| x.id == "R1").expect("reminder");
        assert!(!rem_pending.done);
        let rem_overdue = data.items.iter().find(|x| x.id == "R2").expect("reminder 2");
        assert!(rem_overdue.done);
        assert_eq!(rem_overdue.status, "Selesai");
    }

    #[test]
    fn get_tasks_fallback_classifies_campaigns() {
        let value = json!([
            { "id": "1", "title": "Biasa", "date": "2026-12-30" },
            { "id": "2", "title": "IG | Promo", "date": "2026-12-30" },
            { "id": "3", "title": "Wa blast", "tag": "Whatsapp", "date": "2026-12-30" },
            { "id": "4", "title": "Campaign lama", "tipe": "campaign", "date": "2026-12-20", "enddate": "2026-12-21" }
        ]);
        let data = parse_get_tasks_response(&value, "2026-12-30").expect("array valid");
        assert_eq!(data.items.len(), 4);
        assert_eq!(data.items[0].kind, ItemKind::Task);
        assert_eq!(data.items[1].kind, ItemKind::Campaign);
        assert_eq!(data.items[2].kind, ItemKind::Campaign);
        assert_eq!(data.items[3].kind, ItemKind::Campaign);
        assert!(data.items[3].done);
        assert!(parse_get_tasks_response(&json!({"success": false, "message": "ditolak"}), "2026-12-30").is_err());
        assert!(parse_get_tasks_response(&json!({}), "2026-12-30").is_err());
    }

    #[test]
    fn filters_sorts_and_summarizes_items() {
        let mut rows = vec![
            item("t2", ItemKind::Task, "Zebra", "2026-12-31", ""),
            item("t1", ItemKind::Task, "Alpha", "2026-12-29", ""),
            item("t3", ItemKind::Task, "Tanpa tanggal", "", ""),
            item("e1", ItemKind::Event, "Bazar", "2026-12-28", "2026-12-28"),
            item("r1", ItemKind::Reminder, "Tagihan", "2027-01-02", ""),
        ];
        rows[0].tag = "Marketing".to_string();
        rows[0].description = "Promo akhir tahun".to_string();
        rows[1].done = true;
        let today = "2026-12-30";
        let all = filter_items(&rows, &PlannerFilter::default(), today);
        assert_eq!(all.len(), 5);
        let ids: Vec<&str> = all.iter().map(|x| x.id.as_str()).collect();
        assert_eq!(ids, vec!["e1", "t1", "t2", "r1", "t3"]);

        let pending = filter_items(
            &rows,
            &PlannerFilter {
                status: "pending".to_string(),
                ..Default::default()
            },
            today,
        );
        let ids: Vec<&str> = pending.iter().map(|x| x.id.as_str()).collect();
        assert_eq!(ids, vec!["t2", "r1", "t3"], "event lewat tanggal efektif selesai");
        assert!(!ids.contains(&"e1"));

        let done = filter_items(
            &rows,
            &PlannerFilter {
                status: "done".to_string(),
                ..Default::default()
            },
            today,
        );
        let ids: Vec<&str> = done.iter().map(|x| x.id.as_str()).collect();
        assert_eq!(ids, vec!["e1", "t1"]);

        let searched = filter_items(
            &rows,
            &PlannerFilter {
                q: "promo".to_string(),
                ..Default::default()
            },
            today,
        );
        assert_eq!(searched.len(), 1);
        assert_eq!(searched[0].id, "t2");

        let typed = filter_items(
            &rows,
            &PlannerFilter {
                kind: Some(ItemKind::Reminder),
                ..Default::default()
            },
            today,
        );
        assert_eq!(typed.len(), 1);
        assert_eq!(typed[0].id, "r1");

        let ranged = filter_items(
            &rows,
            &PlannerFilter {
                from: "2026-12-30".to_string(),
                to: "2026-12-31".to_string(),
                ..Default::default()
            },
            today,
        );
        let ids: Vec<&str> = ranged.iter().map(|x| x.id.as_str()).collect();
        assert_eq!(ids, vec!["t2"]);

        let sum = summarize(&rows, today);
        assert_eq!(sum.tasks, 3);
        assert_eq!(sum.campaigns, 0);
        assert_eq!(sum.events, 1);
        assert_eq!(sum.reminders, 1);
        assert_eq!(sum.done, 2);
        assert_eq!(sum.pending, 3);
        assert_eq!(sum.overdue, 0);

        let mut late = rows.clone();
        late.push(item("t9", ItemKind::Task, "Telat", "2026-12-20", ""));
        let sum2 = summarize(&late, today);
        assert_eq!(sum2.overdue, 1);
    }

    #[test]
    fn effective_overdue_auto_completes_non_tasks_only() {
        let today = "2026-12-30";
        let task = item("t", ItemKind::Task, "Task lewat", "2026-12-20", "");
        assert!(!effective_done(&task, today));
        assert!(!is_auto_overdue(task.kind, &task.enddate, &task.date, today));
        let event = item("e", ItemKind::Event, "Event lewat", "2026-12-20", "");
        assert!(effective_done(&event, today));
        let applied = apply_auto(event, today);
        assert!(applied.done);
        assert_eq!(applied.status, "Selesai");
        let reminder = item("r", ItemKind::Reminder, "Reminder nanti", "2026-12-30", "2026-12-31");
        assert!(!effective_done(&reminder, today));
        let camp = item("c", ItemKind::Campaign, "Campaign", "2026-12-20", "2026-12-29");
        assert!(effective_done(&camp, today));
    }

    #[test]
    fn payloads_match_web_contract() {
        let mut task = item("T123", ItemKind::Task, "  Cek stok  ", "2026-12-30", "2026-12-31");
        task.description = "  hitung  ".to_string();
        task.priority = "HIGH".to_string();
        task.tag = "Gudang".to_string();
        task.subtasks = Some("[{\"text\":\"A\"}]".to_string());
        let payload = build_task_payload(&task, true);
        assert_eq!(payload["id"], "T123");
        assert_eq!(payload["title"], "Cek stok");
        assert_eq!(payload["nama"], "Cek stok");
        assert_eq!(payload["type"], "task");
        assert_eq!(payload["tipe"], "task");
        assert_eq!(payload["description"], "hitung");
        assert_eq!(payload["deskripsi"], "hitung");
        assert_eq!(payload["date"], "2026-12-30");
        assert_eq!(payload["mulai"], "2026-12-30");
        assert_eq!(payload["enddate"], "2026-12-31");
        assert_eq!(payload["selesai"], "2026-12-31");
        assert_eq!(payload["priority"], "high");
        assert_eq!(payload["tag"], "Gudang");
        assert_eq!(payload["done"], false);
        assert_eq!(payload["color"], DEFAULT_TASK_COLOR);
        assert_eq!(payload["warna"], DEFAULT_TASK_COLOR);
        assert_eq!(payload["subtasks"], "[{\"text\":\"A\"}]");
        assert_eq!(payload["urutan"], -1);
        assert!(payload.get("endDate").is_none());

        let edit = build_task_payload(&task, false);
        assert_eq!(edit["id"], "T123");
        assert!(edit.get("urutan").is_none());

        let new_task = item("", ItemKind::Task, "Baru", "2026-12-30", "");
        let new_payload = build_task_payload(&new_task, true);
        let new_id = new_payload["id"].as_str().unwrap_or("");
        assert!(new_id.starts_with('T') && new_id.len() > 5);

        let (action, data) = delete_request(&task);
        assert_eq!(action, "deleteTask");
        assert_eq!(data["id"], "T123");
        assert_eq!(data["type"], "task");
        let ev = item("E1", ItemKind::Event, "Event", "2026-12-30", "");
        let (action, data) = delete_request(&ev);
        assert_eq!(action, "deleteCalendarItem");
        assert_eq!(data["type"], "event");

        let env = write_envelope("saveTask", payload);
        assert_eq!(env["action"], "saveTask");
        assert_eq!(env["token"], WRITE_TOKEN);
        assert!(env["data"].is_object());
    }

    #[test]
    fn validates_fields_and_maps_gas_errors() {
        assert!(validate_task_fields("Task", "2026-12-30", "").is_ok());
        assert!(validate_task_fields("Task", "2026-12-30", "2026-12-31").is_ok());
        assert!(validate_task_fields(" ", "2026-12-30", "").is_err());
        assert!(validate_task_fields("Task", "", "").is_err());
        assert!(validate_task_fields("Task", "30-12-2026", "").is_err());
        assert!(validate_task_fields("Task", "2026-12-30", "2026-12-29").is_err());

        assert_eq!(
            gas_response(json!({"success": false, "message": "Kunci tulis tidak valid"}), "Gagal").unwrap_err(),
            "Kunci tulis tidak valid"
        );
        assert_eq!(
            gas_response(json!({"success": false, "msg": "Pesan lama"}), "Gagal").unwrap_err(),
            "Pesan lama"
        );
        assert_eq!(
            gas_response(json!({"success": false}), "Gagal menyimpan").unwrap_err(),
            "Gagal menyimpan"
        );
        assert!(gas_response(json!({"success": true, "result": {}}), "Gagal").is_ok());

        let err = parse_calendar_response(&json!({"success": false, "message": "Akses ditolak"}), "2026-12-30");
        assert_eq!(err.unwrap_err(), "Akses ditolak");
        assert!(parse_calendar_response(&json!({"success": true}), "2026-12-30").is_err());
    }

    #[test]
    fn campaign_detection_handles_prefix_tag_and_type() {
        assert!(is_campaign_like(&json!({"title": "WA | Promo", "tag": ""})));
        assert!(is_campaign_like(&json!({"title": "Promo", "tag": "Tiktok"})));
        assert!(is_campaign_like(&json!({"nama": "Acara", "tipe": "Campaign"})));
        assert!(!is_campaign_like(&json!({"title": "Cek stok", "tag": "Gudang"})));
        assert!(!is_campaign_like(&json!({"title": "IG", "tag": ""})));
    }
}
