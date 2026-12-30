use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use chrono::{DateTime, Utc};
use dioxus::prelude::*;
use reqwest::Method;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::config::{SUPABASE_ANON_KEY, SUPABASE_URL};
use crate::core::http::{friendly_error, http_client, status_error};
use crate::core::print::open_url;

// ---------------------------------------------------------------------------
// Model & logika murni (diuji unit test)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub struct LinkItem {
    pub id: String,
    pub title: String,
    pub url: String,
    pub category_id: Option<String>,
    pub badge: String,
    pub description: String,
    pub lock_pin: String,
    pub click_count: i64,
    pub sort_order: i64,
    pub created_at: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Category {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub sort_order: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LinkDraft {
    pub title: String,
    pub url: String,
    pub category_id: Option<String>,
    pub badge: String,
    pub description: String,
    pub lock_pin: String,
}

#[derive(Deserialize)]
struct RawLink {
    #[serde(default)]
    id: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    category_id: Option<String>,
    #[serde(default)]
    badge: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    lock_pin: Option<String>,
    #[serde(default)]
    click_count: Option<i64>,
    #[serde(default)]
    sort_order: Option<i64>,
    #[serde(default)]
    created_at: Option<String>,
}

#[derive(Deserialize)]
struct RawCategory {
    #[serde(default)]
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    icon: Option<String>,
    #[serde(default)]
    sort_order: Option<i64>,
}

fn clean_opt(value: Option<String>) -> String {
    value.map(|s| s.trim().to_string()).unwrap_or_default()
}

fn clean_category_id(value: Option<String>) -> Option<String> {
    value.and_then(|s| {
        let trimmed = s.trim().to_string();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        }
    })
}

/// Normalisasi baris Supabase `latch_links` (snake_case) ke model UI.
pub fn parse_links(value: &Value) -> Result<Vec<LinkItem>, String> {
    let arr = value
        .as_array()
        .ok_or_else(|| "Format data link dari server tidak dikenali.".to_string())?;
    let rows: Vec<RawLink> = serde_json::from_value(Value::Array(arr.clone()))
        .map_err(|e| format!("Format data link dari server tidak dikenali: {e}"))?;
    Ok(rows
        .into_iter()
        .map(|r| LinkItem {
            id: r.id,
            title: r.title,
            url: r.url,
            category_id: clean_category_id(r.category_id),
            badge: clean_opt(r.badge),
            description: clean_opt(r.description),
            lock_pin: clean_opt(r.lock_pin),
            click_count: r.click_count.unwrap_or(0),
            sort_order: r.sort_order.unwrap_or(0),
            created_at: clean_opt(r.created_at),
        })
        .collect())
}

pub fn parse_categories(value: &Value) -> Result<Vec<Category>, String> {
    let arr = value
        .as_array()
        .ok_or_else(|| "Format data kategori dari server tidak dikenali.".to_string())?;
    let rows: Vec<RawCategory> = serde_json::from_value(Value::Array(arr.clone()))
        .map_err(|e| format!("Format data kategori dari server tidak dikenali: {e}"))?;
    Ok(rows
        .into_iter()
        .map(|c| {
            let icon = clean_opt(c.icon);
            Category {
                id: c.id,
                name: c.name,
                icon: if icon.is_empty() {
                    "folder".to_string()
                } else {
                    icon
                },
                sort_order: c.sort_order.unwrap_or(0),
            }
        })
        .collect())
}

pub fn parse_announcement(value: &Value) -> String {
    value
        .as_array()
        .and_then(|rows| {
            rows.iter().find_map(|row| {
                let is_announcement = row.get("key").and_then(|k| k.as_str()) == Some("announcement");
                if !is_announcement {
                    return None;
                }
                row.get("value")
                    .and_then(|v| v.as_str())
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
            })
        })
        .unwrap_or_else(|| "Selamat datang di LATCH.".to_string())
}

pub fn new_id() -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("id_{:x}{:x}", nanos, seq)
}

pub fn encode_component(input: &str) -> String {
    let mut out = String::new();
    for byte in input.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

pub fn sb_url(base: &str, path: &str) -> String {
    format!("{}/rest/v1/{}", base.trim_end_matches('/'), path)
}

pub fn link_by_id_path(id: &str) -> String {
    format!("latch_links?id=eq.{}", encode_component(id))
}

pub fn category_by_id_path(id: &str) -> String {
    format!("latch_categories?id=eq.{}", encode_component(id))
}

/// Payload insert link (snake_case sesuai kolom Supabase).
pub fn link_insert_body(id: &str, draft: &LinkDraft, sort_order: i64) -> Value {
    json!({
        "id": id,
        "title": draft.title,
        "url": draft.url,
        "category_id": draft.category_id,
        "badge": draft.badge,
        "description": draft.description,
        "lock_pin": draft.lock_pin,
        "click_count": 0,
        "sort_order": sort_order,
    })
}

/// Payload update link: hanya kolom yang boleh diedit (id & click_count tidak ditimpa).
pub fn link_update_body(draft: &LinkDraft) -> Value {
    json!({
        "title": draft.title,
        "url": draft.url,
        "category_id": draft.category_id,
        "badge": draft.badge,
        "description": draft.description,
        "lock_pin": draft.lock_pin,
    })
}

pub fn category_insert_body(id: &str, name: &str, icon: &str, sort_order: i64) -> Value {
    json!({
        "id": id,
        "name": name,
        "icon": if icon.trim().is_empty() { "folder" } else { icon },
        "sort_order": sort_order,
    })
}

pub fn category_update_body(name: &str, icon: &str) -> Value {
    json!({
        "name": name,
        "icon": if icon.trim().is_empty() { "folder" } else { icon },
    })
}

pub fn login_body(pin: &str) -> Value {
    json!({ "p_pin": pin })
}

pub fn click_body(id: &str) -> Value {
    json!({ "p_id": id })
}

pub fn badge_label(badge: &str) -> Option<&'static str> {
    match badge {
        "hot" => Some("Penting"),
        "daily" => Some("Harian"),
        "core" => Some("Inti"),
        "archive" => Some("Arsip"),
        _ => None,
    }
}

pub fn hostname(url: &str) -> String {
    let without_scheme = url
        .split_once("://")
        .map(|(_, rest)| rest)
        .unwrap_or(url);
    let host = without_scheme
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("");
    let host = host.rsplit('@').next().unwrap_or(host);
    let host = host.split(':').next().unwrap_or(host);
    let host = host.strip_prefix("www.").unwrap_or(host);
    host.to_string()
}

pub fn rel_time(iso: &str, now: DateTime<Utc>) -> String {
    if iso.trim().is_empty() {
        return "-".to_string();
    }
    let Ok(parsed) = DateTime::parse_from_rfc3339(iso) else {
        return "-".to_string();
    };
    let diff = now.signed_duration_since(parsed.with_timezone(&Utc)).num_seconds();
    if diff < 60 {
        return "Baru saja".to_string();
    }
    let min = diff / 60;
    if min < 60 {
        return format!("{min} menit lalu");
    }
    let hour = min / 60;
    if hour < 24 {
        return format!("{hour} jam lalu");
    }
    let day = hour / 24;
    if day == 1 {
        return "Kemarin".to_string();
    }
    if day < 7 {
        return format!("{day} hari lalu");
    }
    let week = day / 7;
    if week < 5 {
        return format!("{week} minggu lalu");
    }
    let month = day / 30;
    if month < 12 {
        return format!("{month} bulan lalu");
    }
    format!("{} tahun lalu", day / 365)
}

pub fn filter_links(links: &[LinkItem], active_category: &str, query: &str, popular: bool) -> Vec<LinkItem> {
    let q = query.trim().to_lowercase();
    let mut list: Vec<LinkItem> = links
        .iter()
        .filter(|l| {
            if active_category != "all" && l.category_id.as_deref() != Some(active_category) {
                return false;
            }
            if q.is_empty() {
                return true;
            }
            l.title.to_lowercase().contains(&q) || l.url.to_lowercase().contains(&q)
        })
        .cloned()
        .collect();
    if popular {
        list.sort_by(|a, b| {
            b.click_count
                .cmp(&a.click_count)
                .then_with(|| a.sort_order.cmp(&b.sort_order))
        });
    } else {
        list.sort_by(|a, b| a.sort_order.cmp(&b.sort_order));
    }
    list
}

#[derive(Clone, Debug, PartialEq)]
pub struct LinkGroup {
    pub category_id: Option<String>,
    pub name: String,
    pub links: Vec<LinkItem>,
}

/// Kelompokkan link per kategori (urut sort_order), lalu "Tanpa kategori" di akhir.
pub fn group_links(links: &[LinkItem], categories: &[Category]) -> Vec<LinkGroup> {
    let mut cats: Vec<&Category> = categories.iter().collect();
    cats.sort_by(|a, b| a.sort_order.cmp(&b.sort_order));
    let mut groups: Vec<LinkGroup> = Vec::new();
    for cat in cats {
        let items: Vec<LinkItem> = links
            .iter()
            .filter(|l| l.category_id.as_deref() == Some(cat.id.as_str()))
            .cloned()
            .collect();
        if !items.is_empty() {
            groups.push(LinkGroup {
                category_id: Some(cat.id.clone()),
                name: cat.name.clone(),
                links: items,
            });
        }
    }
    let uncategorized: Vec<LinkItem> = links
        .iter()
        .filter(|l| l.category_id.is_none())
        .cloned()
        .collect();
    if !uncategorized.is_empty() {
        groups.push(LinkGroup {
            category_id: None,
            name: "Tanpa kategori".to_string(),
            links: uncategorized,
        });
    }
    groups
}

// ---------------------------------------------------------------------------
// API Supabase REST (kontrak sama dengan web Productive/latch/js/app.js)
// ---------------------------------------------------------------------------

pub struct LatchData {
    pub links: Vec<LinkItem>,
    pub categories: Vec<Category>,
    pub announcement: String,
}

#[derive(Clone)]
pub struct LatchApi {
    client: reqwest::Client,
    base: String,
    anon: String,
}

impl LatchApi {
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
        write_pin: Option<&str>,
        context: &str,
    ) -> Result<Value, String> {
        let url = sb_url(&self.base, path);
        let mut req = self
            .client
            .request(method.clone(), &url)
            .header("apikey", &self.anon)
            .header("Authorization", format!("Bearer {}", self.anon))
            .header("Accept", "application/json");
        if method != Method::GET {
            req = req
                .header("Content-Type", "application/json")
                .header("Prefer", "return=representation");
        }
        if let Some(pin) = write_pin {
            req = req.header("x-write-token", pin);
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
        serde_json::from_str(&text).map_err(|e| format!("{context} - respons server tidak valid: {e}"))
    }

    pub async fn fetch_data(&self) -> Result<LatchData, String> {
        let links_value = self
            .request(
                Method::GET,
                "latch_links?select=*&order=sort_order.asc",
                None,
                None,
                "Gagal memuat link",
            )
            .await?;
        let categories_value = self
            .request(
                Method::GET,
                "latch_categories?select=*&order=sort_order.asc",
                None,
                None,
                "Gagal memuat kategori",
            )
            .await?;
        let config_value = self
            .request(
                Method::GET,
                "latch_config?select=*",
                None,
                None,
                "Gagal memuat pengaturan",
            )
            .await?;
        Ok(LatchData {
            links: parse_links(&links_value)?,
            categories: parse_categories(&categories_value)?,
            announcement: parse_announcement(&config_value),
        })
    }

    pub async fn login(&self, pin: &str) -> Result<bool, String> {
        let value = self
            .request(
                Method::POST,
                "rpc/latch_login",
                Some(login_body(pin)),
                None,
                "Gagal memverifikasi PIN admin",
            )
            .await?;
        Ok(value.as_bool().unwrap_or(false))
    }

    pub async fn add_link(&self, draft: &LinkDraft, pin: &str, sort_order: i64) -> Result<LinkItem, String> {
        let id = new_id();
        let value = self
            .request(
                Method::POST,
                "latch_links",
                Some(link_insert_body(&id, draft, sort_order)),
                Some(pin),
                "Gagal menambah link",
            )
            .await?;
        parse_links(&value)?
            .into_iter()
            .next()
            .ok_or_else(|| "Server tidak mengembalikan data link baru.".to_string())
    }

    pub async fn update_link(&self, id: &str, draft: &LinkDraft, pin: &str) -> Result<(), String> {
        self.request(
            Method::PATCH,
            &link_by_id_path(id),
            Some(link_update_body(draft)),
            Some(pin),
            "Gagal memperbarui link",
        )
        .await
        .map(|_| ())
    }

    pub async fn delete_link(&self, id: &str, pin: &str) -> Result<(), String> {
        self.request(
            Method::DELETE,
            &link_by_id_path(id),
            None,
            Some(pin),
            "Gagal menghapus link",
        )
        .await
        .map(|_| ())
    }

    pub async fn add_category(&self, name: &str, icon: &str, pin: &str, sort_order: i64) -> Result<Category, String> {
        let id = new_id();
        let value = self
            .request(
                Method::POST,
                "latch_categories",
                Some(category_insert_body(&id, name, icon, sort_order)),
                Some(pin),
                "Gagal menambah kategori",
            )
            .await?;
        parse_categories(&value)?
            .into_iter()
            .next()
            .ok_or_else(|| "Server tidak mengembalikan data kategori baru.".to_string())
    }

    pub async fn update_category(&self, id: &str, name: &str, icon: &str, pin: &str) -> Result<(), String> {
        self.request(
            Method::PATCH,
            &category_by_id_path(id),
            Some(category_update_body(name, icon)),
            Some(pin),
            "Gagal memperbarui kategori",
        )
        .await
        .map(|_| ())
    }

    pub async fn delete_category(&self, id: &str, pin: &str) -> Result<(), String> {
        self.request(
            Method::DELETE,
            &category_by_id_path(id),
            None,
            Some(pin),
            "Gagal menghapus kategori",
        )
        .await
        .map(|_| ())
    }

    pub async fn increment_click(&self, id: &str) -> Result<(), String> {
        self.request(
            Method::POST,
            "rpc/latch_click",
            Some(click_body(id)),
            None,
            "Gagal mencatat klik",
        )
        .await
        .map(|_| ())
    }
}

// ---------------------------------------------------------------------------
// UI
// ---------------------------------------------------------------------------

const ICONS: [&str; 64] = [
    "folder", "code", "book", "file-text", "grid", "inbox", "link-2", "star", "heart", "image",
    "camera", "calendar", "clock", "coffee", "compass", "globe", "home", "layers", "mail",
    "message-circle", "mic", "monitor", "moon", "music", "navigation", "settings", "shield", "tag",
    "target", "terminal", "thumbs-up", "tool", "user", "users", "video", "watch", "wifi", "zap",
    "flag", "hash", "bell", "bookmark", "briefcase", "cloud", "droplet", "filter", "gift",
    "headphone", "help-circle", "life-buoy", "link", "list", "lock", "map", "map-pin", "package",
    "pie-chart", "save", "search", "send", "server", "share-2", "sun", "award",
];

#[derive(Clone, Debug, PartialEq)]
enum LatchLoad {
    Loading,
    Ready,
    Failed(String),
}

#[derive(Clone, Debug, PartialEq)]
enum PendingDelete {
    Link { id: String, title: String },
    Category { id: String, name: String, used: usize },
}

fn reset_link_form(
    mut title: Signal<String>,
    mut url: Signal<String>,
    mut category: Signal<String>,
    mut badge: Signal<String>,
    mut description: Signal<String>,
    mut lock_pin: Signal<String>,
    mut editing: Signal<Option<String>>,
) {
    title.set(String::new());
    url.set(String::new());
    category.set(String::new());
    badge.set(String::new());
    description.set(String::new());
    lock_pin.set(String::new());
    editing.set(None);
}

fn reset_category_form(mut name: Signal<String>, mut icon: Signal<String>, mut editing: Signal<Option<String>>) {
    name.set(String::new());
    icon.set("folder".to_string());
    editing.set(None);
}

#[component]
fn LinkCard(
    link: LinkItem,
    is_admin: bool,
    on_open: EventHandler<(String, String)>,
    on_edit: EventHandler<LinkItem>,
    on_delete: EventHandler<LinkItem>,
) -> Element {
    let host = hostname(&link.url);
    let rel = rel_time(&link.created_at, Utc::now());
    let id_open = link.id.clone();
    let url_open = link.url.clone();
    let link_edit = link.clone();
    let link_delete = link.clone();
    let badge = badge_label(&link.badge);
    let locked = !link.lock_pin.is_empty();
    let meta = format!("{host} · {rel} · {} klik", link.click_count);
    let title = link.title.clone();
    let description = link.description.clone();
    rsx! {
        article { class: "card latch-card",
            div { class: "latch-card-head",
                div { class: "latch-card-title-row",
                    h4 { class: "latch-card-title", "{title}" }
                    if let Some(label) = badge {
                        span { class: "badge badge-info", "{label}" }
                    }
                    if locked {
                        span { class: "badge badge-warning", "Terkunci" }
                    }
                }
                div { class: "latch-card-meta", "{meta}" }
            }
            if !description.is_empty() {
                p { class: "latch-card-desc", "{description}" }
            }
            div { class: "latch-card-actions",
                button {
                    class: "btn btn-primary btn-sm",
                    r#type: "button",
                    onclick: move |_| on_open.call((id_open.clone(), url_open.clone())),
                    "Buka"
                }
                if is_admin {
                    button {
                        class: "btn btn-secondary btn-sm",
                        r#type: "button",
                        onclick: move |_| on_edit.call(link_edit.clone()),
                        "Edit"
                    }
                    button {
                        class: "btn btn-danger btn-sm",
                        r#type: "button",
                        onclick: move |_| on_delete.call(link_delete.clone()),
                        "Hapus"
                    }
                }
            }
        }
    }
}

#[component]
pub fn Latch() -> Element {
    let mut links = use_signal(Vec::<LinkItem>::new);
    let mut categories = use_signal(Vec::<Category>::new);
    let mut announcement = use_signal(String::new);
    let mut status = use_signal(|| LatchLoad::Loading);
    let mut reload = use_signal(|| 0u32);

    let mut query = use_signal(String::new);
    let mut active_cat = use_signal(|| "all".to_string());
    let mut popular = use_signal(|| false);

    let mut admin_pin = use_signal(String::new);
    let mut pin_input = use_signal(String::new);
    let mut show_login = use_signal(|| false);
    let mut login_error = use_signal(|| None::<String>);
    let mut notice = use_signal(|| None::<(bool, String)>);

    let mut editing_link_id = use_signal(|| None::<String>);
    let mut f_title = use_signal(String::new);
    let mut f_url = use_signal(String::new);
    let mut f_category = use_signal(String::new);
    let mut f_badge = use_signal(String::new);
    let mut f_desc = use_signal(String::new);
    let mut f_lock = use_signal(String::new);

    let mut editing_cat_id = use_signal(|| None::<String>);
    let mut c_name = use_signal(String::new);
    let mut c_icon = use_signal(|| "folder".to_string());

    let mut pending_delete = use_signal(|| None::<PendingDelete>);
    let mut deleting = use_signal(|| false);

    // Muat data awal & saat "Coba lagi".
    use_effect(move || {
        let _ = reload();
        status.set(LatchLoad::Loading);
        spawn(async move {
            let result = match LatchApi::new() {
                Ok(api) => api.fetch_data().await,
                Err(e) => Err(e),
            };
            match result {
                Ok(data) => {
                    links.set(data.links);
                    categories.set(data.categories);
                    announcement.set(data.announcement);
                    status.set(LatchLoad::Ready);
                }
                Err(e) => status.set(LatchLoad::Failed(e)),
            }
        });
    });

    let mut do_login = move |_: ()| {
        let raw_pin = pin_input().trim().to_string();
        if raw_pin.is_empty() {
            login_error.set(Some("Masukkan PIN admin.".to_string()));
            return;
        }
        login_error.set(None);
        spawn(async move {
            let result = match LatchApi::new() {
                Ok(api) => api.login(&raw_pin).await,
                Err(e) => Err(e),
            };
            match result {
                Ok(true) => {
                    admin_pin.set(raw_pin);
                    pin_input.set(String::new());
                    show_login.set(false);
                    notice.set(Some((true, "Mode admin aktif.".to_string())));
                }
                Ok(false) => login_error.set(Some("PIN admin salah.".to_string())),
                Err(e) => login_error.set(Some(e)),
            }
        });
    };

    let mut logout = move |_: ()| {
        admin_pin.set(String::new());
        show_login.set(false);
        login_error.set(None);
        reset_link_form(f_title, f_url, f_category, f_badge, f_desc, f_lock, editing_link_id);
        reset_category_form(c_name, c_icon, editing_cat_id);
        notice.set(Some((true, "Mode admin ditutup.".to_string())));
    };

    let mut open_link = move |(id, url): (String, String)| match open_url(&url) {
        Ok(()) => {
            if let Some(item) = links.write().iter_mut().find(|l| l.id == id) {
                item.click_count += 1;
            }
            spawn(async move {
                if let Ok(api) = LatchApi::new() {
                    let _ = api.increment_click(&id).await;
                }
            });
        }
        Err(e) => notice.set(Some((false, e))),
    };

    let mut edit_link = move |link: LinkItem| {
        f_title.set(link.title);
        f_url.set(link.url);
        f_category.set(link.category_id.unwrap_or_default());
        f_badge.set(link.badge);
        f_desc.set(link.description);
        f_lock.set(link.lock_pin);
        editing_link_id.set(Some(link.id));
    };

    let mut ask_delete_link = move |link: LinkItem| {
        pending_delete.set(Some(PendingDelete::Link {
            id: link.id,
            title: link.title,
        }));
    };

    let mut save_link = move |_: ()| {
        let pin_value = admin_pin();
        if pin_value.is_empty() {
            notice.set(Some((false, "Masuk mode admin terlebih dahulu.".to_string())));
            return;
        }
        let title = f_title().trim().to_string();
        let url = f_url().trim().to_string();
        if title.is_empty() || url.is_empty() {
            notice.set(Some((false, "Judul dan URL wajib diisi.".to_string())));
            return;
        }
        let category_value = f_category();
        let draft = LinkDraft {
            title,
            url,
            category_id: if category_value.is_empty() {
                None
            } else {
                Some(category_value)
            },
            badge: f_badge(),
            description: f_desc().trim().to_string(),
            lock_pin: f_lock().trim().to_string(),
        };
        let edit_id = editing_link_id();
        spawn(async move {
            let api = match LatchApi::new() {
                Ok(api) => api,
                Err(e) => {
                    notice.set(Some((false, e)));
                    return;
                }
            };
            match edit_id {
                Some(id) => match api.update_link(&id, &draft, &pin_value).await {
                    Ok(()) => {
                        if let Some(item) = links.write().iter_mut().find(|l| l.id == id) {
                            item.title = draft.title.clone();
                            item.url = draft.url.clone();
                            item.category_id = draft.category_id.clone();
                            item.badge = draft.badge.clone();
                            item.description = draft.description.clone();
                            item.lock_pin = draft.lock_pin.clone();
                        }
                        reset_link_form(f_title, f_url, f_category, f_badge, f_desc, f_lock, editing_link_id);
                        notice.set(Some((true, "Link diperbarui.".to_string())));
                    }
                    Err(e) => notice.set(Some((false, e))),
                },
                None => {
                    let sort_order = links.peek().iter().map(|l| l.sort_order).max().unwrap_or(-1) + 1;
                    match api.add_link(&draft, &pin_value, sort_order).await {
                        Ok(item) => {
                            links.write().push(item);
                            reset_link_form(f_title, f_url, f_category, f_badge, f_desc, f_lock, editing_link_id);
                            notice.set(Some((true, "Link ditambahkan.".to_string())));
                        }
                        Err(e) => notice.set(Some((false, e))),
                    }
                }
            }
        });
    };

    let mut edit_category = move |cat: Category| {
        c_name.set(cat.name);
        c_icon.set(cat.icon);
        editing_cat_id.set(Some(cat.id));
    };

    let mut save_category = move |_: ()| {
        let pin_value = admin_pin();
        if pin_value.is_empty() {
            notice.set(Some((false, "Masuk mode admin terlebih dahulu.".to_string())));
            return;
        }
        let name = c_name().trim().to_string();
        if name.is_empty() {
            notice.set(Some((false, "Nama kategori wajib diisi.".to_string())));
            return;
        }
        let icon = c_icon();
        let edit_id = editing_cat_id();
        spawn(async move {
            let api = match LatchApi::new() {
                Ok(api) => api,
                Err(e) => {
                    notice.set(Some((false, e)));
                    return;
                }
            };
            match edit_id {
                Some(id) => match api.update_category(&id, &name, &icon, &pin_value).await {
                    Ok(()) => {
                        if let Some(cat) = categories.write().iter_mut().find(|c| c.id == id) {
                            cat.name = name.clone();
                            cat.icon = icon.clone();
                        }
                        reset_category_form(c_name, c_icon, editing_cat_id);
                        notice.set(Some((true, "Kategori diperbarui.".to_string())));
                    }
                    Err(e) => notice.set(Some((false, e))),
                },
                None => {
                    let sort_order = categories.peek().iter().map(|c| c.sort_order).max().unwrap_or(-1) + 1;
                    match api.add_category(&name, &icon, &pin_value, sort_order).await {
                        Ok(cat) => {
                            categories.write().push(cat);
                            reset_category_form(c_name, c_icon, editing_cat_id);
                            notice.set(Some((true, "Kategori ditambahkan.".to_string())));
                        }
                        Err(e) => notice.set(Some((false, e))),
                    }
                }
            }
        });
    };

    let mut confirm_delete = move |_: ()| {
        let Some(job) = pending_delete() else {
            return;
        };
        if deleting() {
            return;
        }
        let pin_value = admin_pin();
        if pin_value.is_empty() {
            pending_delete.set(None);
            notice.set(Some((
                false,
                "Mode admin sudah berakhir. Masuk kembali untuk menghapus.".to_string(),
            )));
            return;
        }
        deleting.set(true);
        spawn(async move {
            let api = match LatchApi::new() {
                Ok(api) => api,
                Err(e) => {
                    deleting.set(false);
                    pending_delete.set(None);
                    notice.set(Some((false, e)));
                    return;
                }
            };
            match job {
                PendingDelete::Link { id, title } => match api.delete_link(&id, &pin_value).await {
                    Ok(()) => {
                        links.write().retain(|l| l.id != id);
                        notice.set(Some((true, format!("\"{title}\" dihapus."))));
                    }
                    Err(e) => notice.set(Some((false, e))),
                },
                PendingDelete::Category { id, name, .. } => {
                    match api.delete_category(&id, &pin_value).await {
                        Ok(()) => {
                            categories.write().retain(|c| c.id != id);
                            for item in links.write().iter_mut() {
                                if item.category_id.as_deref() == Some(id.as_str()) {
                                    item.category_id = None;
                                }
                            }
                            if active_cat() == id {
                                active_cat.set("all".to_string());
                            }
                            notice.set(Some((true, format!("Kategori \"{name}\" dihapus."))));
                        }
                        Err(e) => notice.set(Some((false, e))),
                    }
                }
            }
            deleting.set(false);
            pending_delete.set(None);
        });
    };

    let all_links = links();
    let cats = categories();
    let is_admin = !admin_pin().is_empty();
    let active = active_cat();
    let filtered = filter_links(&all_links, &active, &query(), popular());
    let sections = group_links(&filtered, &cats);

    let mut sorted_cats: Vec<Category> = cats.clone();
    sorted_cats.sort_by(|a, b| a.sort_order.cmp(&b.sort_order).then_with(|| a.id.cmp(&b.id)));

    let mut chips: Vec<(String, String, String, usize, bool)> = vec![(
        "all".to_string(),
        "all".to_string(),
        "Semua".to_string(),
        all_links.len(),
        active == "all",
    )];
    for cat in sorted_cats.iter() {
        let count = all_links
            .iter()
            .filter(|l| l.category_id.as_deref() == Some(cat.id.as_str()))
            .count();
        chips.push((
            cat.id.clone(),
            cat.id.clone(),
            cat.name.clone(),
            count,
            active == cat.id,
        ));
    }

    let status_now = status();
    let is_ready = status_now == LatchLoad::Ready;
    let notice_now = notice();
    let pending_now = pending_delete();
    let modal_message: Option<String> = pending_now.as_ref().map(|job| match job {
        PendingDelete::Link { title, .. } => format!("\"{title}\" akan dihapus permanen."),
        PendingDelete::Category { name, used, .. } => {
            if *used > 0 {
                format!("Kategori \"{name}\" akan dihapus. {used} link di dalamnya tidak ikut terhapus, hanya kehilangan kategori.")
            } else {
                format!("Kategori \"{name}\" akan dihapus permanen.")
            }
        }
    });
    let editing_link = editing_link_id().is_some();
    let editing_cat = editing_cat_id().is_some();
    let announcement_now = announcement();
    let login_err = login_error();
    let show_login_now = show_login() && !is_admin;
    let filter_empty_text = if all_links.is_empty() {
        "Belum ada link. Tambahkan link pertama lewat Mode Admin.".to_string()
    } else {
        "Tidak ada link yang cocok dengan filter atau pencarian.".to_string()
    };
    let login_err_text = login_err;
    let f_category_now = f_category();
    let f_badge_now = f_badge();
    let c_icon_now = c_icon();

    let body: Element = match status_now {
        LatchLoad::Loading => rsx! {
            div { class: "state-panel",
                div { class: "spinner" }
                p { "Memuat data LATCH..." }
            }
        },
        LatchLoad::Failed(message) => rsx! {
            div { class: "state-panel error", role: "alert",
                p { class: "state-title", "Gagal memuat data" }
                p { "{message}" }
                button {
                    class: "btn btn-primary",
                    r#type: "button",
                    onclick: move |_| reload.set(reload() + 1),
                    "Coba lagi"
                }
            }
        },
        LatchLoad::Ready => rsx! {
            if is_admin {
                div { class: "latch-admin",
                    div { class: "card latch-admin-card",
                        h3 { class: "m-section-title", if editing_link { "Edit Link" } else { "Tambah Link" } }
                        div { class: "field-row",
                            label { class: "field",
                                span { class: "field-label", "Judul *" }
                                input {
                                    class: "input",
                                    r#type: "text",
                                    value: "{f_title}",
                                    oninput: move |evt| f_title.set(evt.value()),
                                    onkeydown: move |evt| evt.stop_propagation(),
                                }
                            }
                            label { class: "field",
                                span { class: "field-label", "URL *" }
                                input {
                                    class: "input",
                                    r#type: "text",
                                    value: "{f_url}",
                                    placeholder: "https://...",
                                    oninput: move |evt| f_url.set(evt.value()),
                                    onkeydown: move |evt| evt.stop_propagation(),
                                }
                            }
                        }
                        div { class: "field-row",
                            label { class: "field",
                                span { class: "field-label", "Kategori" }
                                select {
                                    class: "select",
                                    value: "{f_category_now}",
                                    onchange: move |evt| f_category.set(evt.value()),
                                    option { value: "", "Tanpa kategori" }
                                    for cat in sorted_cats.iter() {
                                        option { key: "{cat.id}", value: "{cat.id}", "{cat.name}" }
                                    }
                                }
                            }
                            label { class: "field",
                                span { class: "field-label", "Badge" }
                                select {
                                    class: "select",
                                    value: "{f_badge_now}",
                                    onchange: move |evt| f_badge.set(evt.value()),
                                    option { value: "", "Tanpa badge" }
                                    option { value: "hot", "Penting" }
                                    option { value: "daily", "Harian" }
                                    option { value: "core", "Inti" }
                                    option { value: "archive", "Arsip" }
                                }
                            }
                        }
                        div { class: "field-row",
                            label { class: "field",
                                span { class: "field-label", "Deskripsi" }
                                input {
                                    class: "input",
                                    r#type: "text",
                                    value: "{f_desc}",
                                    oninput: move |evt| f_desc.set(evt.value()),
                                    onkeydown: move |evt| evt.stop_propagation(),
                                }
                            }
                            label { class: "field",
                                span { class: "field-label", "PIN kunci (opsional)" }
                                input {
                                    class: "input",
                                    r#type: "text",
                                    value: "{f_lock}",
                                    oninput: move |evt| f_lock.set(evt.value()),
                                    onkeydown: move |evt| evt.stop_propagation(),
                                }
                            }
                        }
                        div { class: "latch-form-actions",
                            button {
                                class: "btn btn-primary",
                                r#type: "button",
                                onclick: move |_| save_link(()),
                                if editing_link { "Simpan Perubahan" } else { "Tambah Link" }
                            }
                            if editing_link {
                                button {
                                    class: "btn btn-secondary",
                                    r#type: "button",
                                    onclick: move |_| reset_link_form(f_title, f_url, f_category, f_badge, f_desc, f_lock, editing_link_id),
                                    "Batal Edit"
                                }
                            }
                        }
                    }

                    div { class: "card latch-admin-card",
                        h3 { class: "m-section-title", if editing_cat { "Edit Kategori" } else { "Kelola Kategori" } }
                        div { class: "latch-cat-list",
                            for cat in sorted_cats.iter() {
                                {
                                    let cat_id = cat.id.clone();
                                    let cat_name = cat.name.clone();
                                    let used = all_links
                                        .iter()
                                        .filter(|l| l.category_id.as_deref() == Some(cat.id.as_str()))
                                        .count();
                                    let cat_edit = cat.clone();
                                    rsx! {
                                        div { key: "{cat_id}", class: "latch-cat-row",
                                            span { "{cat_name}" }
                                            span { class: "latch-cat-icon", "{cat.icon}" }
                                            div { class: "latch-cat-actions",
                                                button {
                                                    class: "btn btn-secondary btn-sm",
                                                    r#type: "button",
                                                    onclick: move |_| edit_category(cat_edit.clone()),
                                                    "Edit"
                                                }
                                                button {
                                                    class: "btn btn-danger btn-sm",
                                                    r#type: "button",
                                                    onclick: {
                                                        let del_id = cat_id.clone();
                                                        let del_name = cat_name.clone();
                                                        move |_| pending_delete.set(Some(PendingDelete::Category {
                                                            id: del_id.clone(),
                                                            name: del_name.clone(),
                                                            used,
                                                        }))
                                                    },
                                                    "Hapus"
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            if sorted_cats.is_empty() {
                                p { class: "m-note", "Belum ada kategori." }
                            }
                        }
                        div { class: "latch-cat-form",
                            input {
                                class: "input",
                                r#type: "text",
                                value: "{c_name}",
                                placeholder: "Nama kategori baru",
                                oninput: move |evt| c_name.set(evt.value()),
                                onkeydown: move |evt| evt.stop_propagation(),
                            }
                            select {
                                class: "select latch-icon-select",
                                value: "{c_icon_now}",
                                onchange: move |evt| c_icon.set(evt.value()),
                                for icon in ICONS {
                                    option { key: "{icon}", value: "{icon}", "{icon}" }
                                }
                            }
                            button {
                                class: "btn btn-primary",
                                r#type: "button",
                                onclick: move |_| save_category(()),
                                if editing_cat { "Simpan Kategori" } else { "Tambah Kategori" }
                            }
                            if editing_cat {
                                button {
                                    class: "btn btn-secondary",
                                    r#type: "button",
                                    onclick: move |_| reset_category_form(c_name, c_icon, editing_cat_id),
                                    "Batal"
                                }
                            }
                        }
                    }
                }
            }

            div { class: "chip-row latch-chips",
                for (cat_key, cat_action, cat_label, count, is_active) in chips {
                    button {
                        key: "{cat_key}",
                        class: if is_active { "chip active" } else { "chip" },
                        r#type: "button",
                        onclick: move |_| active_cat.set(cat_action.clone()),
                        "{cat_label} ({count})"
                    }
                }
            }

            if filtered.is_empty() {
                div { class: "state-panel", "{filter_empty_text}" }
            } else {
                for group in sections {
                    section { key: "{group.name}", class: "latch-group",
                        h3 { class: "latch-group-title", "{group.name}" }
                        div { class: "latch-grid",
                            for link in group.links {
                                LinkCard {
                                    key: "{link.id}",
                                    link,
                                    is_admin,
                                    on_open: move |args| open_link(args),
                                    on_edit: move |link| edit_link(link),
                                    on_delete: move |link| ask_delete_link(link),
                                }
                            }
                        }
                    }
                }
            }
        },
    };

    rsx! {
        div { class: "tool-latch",
            div { class: "latch-head",
                p { class: "m-sub",
                    "Portal pengumpul dan manajemen tautan berkas penting kebutuhan operasional. Data dibaca dan ditulis ke Supabase yang sama dengan web LATCH."
                }
            }

            if !announcement_now.is_empty() && is_ready {
                div { class: "latch-announce", "{announcement_now}" }
            }

            if let Some((ok, text)) = notice_now {
                div {
                    class: if ok { "latch-notice ok" } else { "latch-notice err" },
                    role: if ok { "status" } else { "alert" },
                    span { "{text}" }
                    button {
                        class: "btn btn-ghost btn-sm",
                        r#type: "button",
                        onclick: move |_| notice.set(None),
                        "Tutup"
                    }
                }
            }

            div { class: "latch-toolbar",
                input {
                    class: "input search-input",
                    r#type: "text",
                    value: "{query}",
                    placeholder: "Cari judul atau URL link...",
                    oninput: move |evt| query.set(evt.value()),
                    onkeydown: move |evt| evt.stop_propagation(),
                }
                button {
                    class: "btn btn-secondary btn-sm",
                    r#type: "button",
                    onclick: move |_| popular.set(!popular()),
                    if popular() { "Urutan: Populer" } else { "Urutan: Terbaru" }
                }
                if is_admin {
                    button {
                        class: "btn btn-secondary btn-sm",
                        r#type: "button",
                        onclick: move |_| logout(()),
                        "Keluar Admin"
                    }
                } else {
                    button {
                        class: "btn btn-primary btn-sm",
                        r#type: "button",
                        onclick: move |_| show_login.set(!show_login()),
                        "Mode Admin"
                    }
                }
            }

            if show_login_now {
                div { class: "card latch-login",
                    h4 { "Masuk Mode Admin" }
                    p { class: "m-sub", "Masukkan PIN admin LATCH untuk menambah, mengubah, atau menghapus link dan kategori." }
                    div { class: "latch-login-row",
                        input {
                            class: "input",
                            r#type: "password",
                            value: "{pin_input}",
                            placeholder: "PIN admin",
                            oninput: move |evt| pin_input.set(evt.value()),
                            onkeydown: move |evt: KeyboardEvent| {
                                evt.stop_propagation();
                                if evt.key() == Key::Enter {
                                    do_login(());
                                }
                            },
                        }
                        button {
                            class: "btn btn-primary",
                            r#type: "button",
                            onclick: move |_| do_login(()),
                            "Masuk"
                        }
                        button {
                            class: "btn btn-ghost",
                            r#type: "button",
                            onclick: move |_| {
                                show_login.set(false);
                                login_error.set(None);
                                pin_input.set(String::new());
                            },
                            "Batal"
                        }
                    }
                    if let Some(err) = login_err_text {
                        div { class: "m-error", role: "alert", "{err}" }
                    }
                }
            }

            {body}

            if let Some(message) = modal_message {
                div { class: "modal-backdrop", role: "dialog", "aria-modal": "true",
                    div { class: "modal modal-sm",
                        div { class: "modal-header",
                            h2 { class: "modal-title", "Konfirmasi Hapus" }
                        }
                        div { class: "modal-body",
                            p { class: "modal-message", "{message}" }
                        }
                        div { class: "modal-footer",
                            button {
                                class: "btn btn-secondary",
                                r#type: "button",
                                disabled: deleting(),
                                onclick: move |_| pending_delete.set(None),
                                "Batal"
                            }
                            button {
                                class: "btn btn-danger",
                                r#type: "button",
                                disabled: deleting(),
                                onclick: move |_| confirm_delete(()),
                                if deleting() { "Menghapus..." } else { "Hapus" }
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
    use chrono::TimeZone;

    fn sample_link(id: &str, title: &str, category: Option<&str>, clicks: i64, order: i64) -> LinkItem {
        LinkItem {
            id: id.to_string(),
            title: title.to_string(),
            url: format!("https://contoh.id/{id}"),
            category_id: category.map(|s| s.to_string()),
            badge: "hot".to_string(),
            description: String::new(),
            lock_pin: String::new(),
            click_count: clicks,
            sort_order: order,
            created_at: "2026-09-20T01:00:00Z".to_string(),
        }
    }

    #[test]
    fn parse_links_normalizes_snake_case_and_nulls() {
        let value = json!([
            {
                "id": "l1", "title": "Docs", "url": "https://docs.contoh.id",
                "category_id": "cat1", "badge": "daily", "description": "Panduan",
                "lock_pin": "1234", "click_count": 7, "sort_order": 2,
                "created_at": "2026-09-20T01:00:00+00:00"
            },
            {
                "id": "l2", "title": "Tanpa kategori", "url": "https://b.contoh.id",
                "category_id": "", "badge": null, "description": null,
                "lock_pin": null, "click_count": null, "sort_order": null,
                "created_at": null
            }
        ]);
        let links = parse_links(&value).expect("format valid");
        assert_eq!(links.len(), 2);
        assert_eq!(links[0].category_id.as_deref(), Some("cat1"));
        assert_eq!(links[0].click_count, 7);
        assert_eq!(links[0].sort_order, 2);
        assert_eq!(links[1].category_id, None);
        assert_eq!(links[1].badge, "");
        assert_eq!(links[1].description, "");
        assert_eq!(links[1].lock_pin, "");
        assert_eq!(links[1].click_count, 0);
        assert_eq!(links[1].sort_order, 0);
        assert_eq!(links[1].created_at, "");
        assert!(parse_links(&json!({"bukan": "array"})).is_err());
    }

    #[test]
    fn parse_categories_and_announcement_apply_defaults() {
        let cats = parse_categories(&json!([
            {"id": "c1", "name": "Docs", "icon": "book", "sort_order": 3},
            {"id": "c2", "name": "Lain", "icon": null, "sort_order": null}
        ]))
        .expect("kategori valid");
        assert_eq!(cats[0].icon, "book");
        assert_eq!(cats[0].sort_order, 3);
        assert_eq!(cats[1].icon, "folder");
        assert_eq!(cats[1].sort_order, 0);

        let cfg = json!([{"key": "lain", "value": "x"}, {"key": "announcement", "value": " Halo tim "}]);
        assert_eq!(parse_announcement(&cfg), "Halo tim");
        assert_eq!(parse_announcement(&json!([])), "Selamat datang di LATCH.");
    }

    #[test]
    fn request_payloads_follow_supabase_contract() {
        let draft = LinkDraft {
            title: "Docs".to_string(),
            url: "https://docs.contoh.id".to_string(),
            category_id: Some("cat1".to_string()),
            badge: "hot".to_string(),
            description: "Panduan".to_string(),
            lock_pin: "".to_string(),
        };
        let insert = link_insert_body("id_abc", &draft, 4);
        assert_eq!(insert["id"], "id_abc");
        assert_eq!(insert["title"], "Docs");
        assert_eq!(insert["category_id"], "cat1");
        assert_eq!(insert["click_count"], 0);
        assert_eq!(insert["sort_order"], 4);
        assert_eq!(insert["badge"], "hot");

        let mut no_cat = draft.clone();
        no_cat.category_id = None;
        let update = link_update_body(&no_cat);
        assert!(update.get("id").is_none());
        assert!(update.get("click_count").is_none());
        assert!(update.get("sort_order").is_none());
        assert!(update["category_id"].is_null());
        assert_eq!(update["title"], "Docs");

        let cat_insert = category_insert_body("id_cat", "Docs", "book", 2);
        assert_eq!(cat_insert["id"], "id_cat");
        assert_eq!(cat_insert["name"], "Docs");
        assert_eq!(cat_insert["icon"], "book");
        assert_eq!(cat_insert["sort_order"], 2);
        let cat_update = category_update_body("Docs Baru", "");
        assert_eq!(cat_update["icon"], "folder");
        assert_eq!(cat_update["name"], "Docs Baru");

        assert_eq!(login_body("1234"), json!({"p_pin": "1234"}));
        assert_eq!(click_body("id_abc"), json!({"p_id": "id_abc"}));
        assert_eq!(sb_url("https://x.supabase.co/", "latch_links"), "https://x.supabase.co/rest/v1/latch_links");
        assert_eq!(encode_component("id_abc"), "id_abc");
        assert_eq!(encode_component("a b/c"), "a%20b%2Fc");
        assert_eq!(link_by_id_path("id_abc"), "latch_links?id=eq.id_abc");
        assert_eq!(category_by_id_path("cat 1"), "latch_categories?id=eq.cat%201");
    }

    #[test]
    fn filtering_sorting_and_grouping_work() {
        let links = vec![
            sample_link("a", "Zeta Docs", Some("cat1"), 2, 1),
            sample_link("b", "Alpha Sheet", Some("cat2"), 9, 2),
            sample_link("c", "Beta Docs", None, 9, 0),
            sample_link("d", "Gamma", Some("cat1"), 0, 0),
        ];
        let latest = filter_links(&links, "all", "", false);
        assert_eq!(latest.iter().map(|l| l.id.as_str()).collect::<Vec<_>>(), vec!["c", "d", "a", "b"]);
        let pop = filter_links(&links, "all", "", true);
        assert_eq!(pop[0].id, "c");
        assert_eq!(pop[1].id, "b");
        assert_eq!(pop[2].id, "a");

        let only_cat1 = filter_links(&links, "cat1", "", false);
        assert_eq!(only_cat1.len(), 2);
        assert!(only_cat1.iter().all(|l| l.category_id.as_deref() == Some("cat1")));
        let search = filter_links(&links, "all", "docs", false);
        assert_eq!(search.len(), 2);
        assert_eq!(search[1].title, "Zeta Docs");

        let cats = vec![
            Category { id: "cat2".into(), name: "Sheets".into(), icon: "grid".into(), sort_order: 2 },
            Category { id: "cat1".into(), name: "Docs".into(), icon: "book".into(), sort_order: 1 },
            Category { id: "empty".into(), name: "Kosong".into(), icon: "folder".into(), sort_order: 0 },
        ];
        let groups = group_links(&links, &cats);
        let names: Vec<&str> = groups.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(names, vec!["Docs", "Sheets", "Tanpa kategori"]);
        assert_eq!(groups[0].links.len(), 2);
        assert_eq!(groups[2].links[0].id, "c");
    }

    #[test]
    fn badge_hostname_and_relative_time() {
        assert_eq!(badge_label("hot"), Some("Penting"));
        assert_eq!(badge_label("archive"), Some("Arsip"));
        assert_eq!(badge_label(""), None);
        assert_eq!(hostname("https://www.contoh.id/a/b?x=1"), "contoh.id");
        assert_eq!(hostname("http://user@sub.contoh.id:8080/x"), "sub.contoh.id");
        assert_eq!(hostname("bukan url"), "bukan url");

        let now = Utc.with_ymd_and_hms(2026, 9, 20, 12, 0, 0).unwrap();
        assert_eq!(rel_time("", now), "-");
        assert_eq!(rel_time("tidak valid", now), "-");
        assert_eq!(rel_time("2026-09-20T11:59:30Z", now), "Baru saja");
        assert_eq!(rel_time("2026-09-20T11:30:00Z", now), "30 menit lalu");
        assert_eq!(rel_time("2026-09-20T10:00:00Z", now), "2 jam lalu");
        assert_eq!(rel_time("2026-09-19T10:00:00Z", now), "Kemarin");
        assert_eq!(rel_time("2026-09-17T12:00:00Z", now), "3 hari lalu");
        assert_eq!(rel_time("2026-09-05T12:00:00Z", now), "2 minggu lalu");
        assert_eq!(rel_time("2026-07-01T12:00:00Z", now), "2 bulan lalu");
        assert_eq!(rel_time("2024-01-01T12:00:00Z", now), "2 tahun lalu");
    }

    #[test]
    fn new_ids_are_unique_and_well_formed() {
        let a = new_id();
        let b = new_id();
        assert_ne!(a, b);
        assert!(a.starts_with("id_"));
    }
}
