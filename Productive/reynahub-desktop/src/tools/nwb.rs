use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::OnceLock;

use dioxus::prelude::*;
use regex::Regex;
use serde_json::{Map, Value};

use crate::config::{NWB_FUNCTION_URL, NWB_PUBLISHABLE_KEY};
use crate::core::http::{friendly_error, http_client};
use crate::tools::analytic::{chart_color, donut_arcs, format_pct, format_rp_compact, vertical_bars};
use crate::tools::faktur::{format_int_dots, format_rp};

// ---------------------------------------------------------------------------
// Model workspace V2 + logika murni (diuji unit test)
// ---------------------------------------------------------------------------

const INVALID_WORKSPACE: &str = "Isi ruang kerja tidak sesuai format V2";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stamp {
    pub day: String,
    pub hour: f64,
    pub ts: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct NwbItem {
    pub sku: String,
    pub name: String,
    pub variation: String,
    pub qty: f64,
    pub returned: f64,
    pub before: f64,
    pub after: f64,
    pub seller_discount: f64,
    pub platform_discount: f64,
    pub refund: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct NwbOrder {
    pub key: String,
    pub platform: String,
    pub id: String,
    pub status: String,
    pub raw_status: String,
    pub cancelled: bool,
    pub completed: bool,
    pub returned: bool,
    pub created: Stamp,
    pub paid: Option<Stamp>,
    pub shipped: Option<Stamp>,
    pub delivered: Option<Stamp>,
    pub cancelled_at: Option<Stamp>,
    pub amount: f64,
    pub refund: f64,
    pub seller_voucher: f64,
    pub payment: String,
    pub pay: String,
    pub province: String,
    pub city: String,
    pub courier: String,
    pub buyer: String,
    pub creator: String,
    pub channel: String,
    pub reason: String,
    pub cancel_by: String,
    pub items: Vec<NwbItem>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HppEntry {
    pub date: String,
    pub cost: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum HppValue {
    Fixed(f64),
    History(Vec<HppEntry>),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct NwbConfig {
    pub hpp: HashMap<String, HppValue>,
    pub fees: HashMap<String, f64>,
    pub pack: Option<f64>,
    pub extra: Option<f64>,
    pub mapping: HashMap<String, String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct NwbWorkspace {
    pub version: i64,
    pub orders: Vec<NwbOrder>,
    pub config: NwbConfig,
    pub origin: String,
    pub diagnostics_len: usize,
    pub history_len: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LoadedWorkspace {
    pub workspace: NwbWorkspace,
    pub updated_at: Option<String>,
    pub bytes: Option<f64>,
}

fn json_num(v: Option<&Value>) -> f64 {
    match v {
        Some(Value::Number(n)) => n.as_f64().filter(|x| x.is_finite()).unwrap_or(0.0),
        Some(Value::String(s)) => s.trim().parse::<f64>().ok().filter(|x| x.is_finite()).unwrap_or(0.0),
        _ => 0.0,
    }
}

fn json_opt_num(v: Option<&Value>) -> Option<f64> {
    match v? {
        Value::Number(n) => n.as_f64().filter(|x| x.is_finite()),
        Value::String(s) => s.trim().parse::<f64>().ok().filter(|x| x.is_finite()),
        _ => None,
    }
}

fn str_field(obj: &Map<String, Value>, key: &str) -> String {
    obj.get(key).and_then(Value::as_str).unwrap_or("").to_string()
}

fn parse_stamp(v: Option<&Value>) -> Option<Stamp> {
    let obj = v?.as_object()?;
    let day = str_field(obj, "day");
    if day.is_empty() {
        return None;
    }
    Some(Stamp {
        day,
        hour: json_num(obj.get("hour")),
        ts: json_opt_num(obj.get("ts")),
    })
}

fn parse_item(obj: &Map<String, Value>) -> NwbItem {
    let sku_raw = str_field(obj, "sku");
    let name_raw = str_field(obj, "name");
    let variation_raw = str_field(obj, "variation");
    NwbItem {
        sku: if sku_raw.is_empty() { "Tanpa SKU".to_string() } else { sku_raw },
        name: if name_raw.is_empty() { "Produk".to_string() } else { name_raw },
        variation: if variation_raw.is_empty() { "Default".to_string() } else { variation_raw },
        qty: json_num(obj.get("qty")),
        returned: json_num(obj.get("returned")),
        before: json_num(obj.get("before")),
        after: json_num(obj.get("after")),
        seller_discount: json_num(obj.get("sellerDiscount")),
        platform_discount: json_num(obj.get("platformDiscount")),
        refund: json_num(obj.get("refund")),
    }
}

fn parse_order(v: &Value) -> Result<NwbOrder, String> {
    let obj = v.as_object().ok_or_else(|| INVALID_WORKSPACE.to_string())?;
    let key = obj
        .get("key")
        .and_then(Value::as_str)
        .ok_or_else(|| INVALID_WORKSPACE.to_string())?
        .to_string();
    let id = obj
        .get("id")
        .and_then(Value::as_str)
        .ok_or_else(|| INVALID_WORKSPACE.to_string())?
        .to_string();
    let created = parse_stamp(obj.get("created")).ok_or_else(|| INVALID_WORKSPACE.to_string())?;
    let amount = obj
        .get("amount")
        .and_then(Value::as_f64)
        .filter(|x| x.is_finite())
        .ok_or_else(|| INVALID_WORKSPACE.to_string())?;
    let items_arr = obj
        .get("items")
        .and_then(Value::as_array)
        .ok_or_else(|| INVALID_WORKSPACE.to_string())?;
    let items = items_arr
        .iter()
        .filter_map(|it| it.as_object().map(parse_item))
        .collect::<Vec<_>>();

    let raw_status = str_field(obj, "rawStatus");
    let status_raw = str_field(obj, "status");
    let status = if status_raw.is_empty() { raw_status.clone() } else { status_raw };
    let low_status = raw_status.to_lowercase();
    let cancelled = obj.get("cancelled").and_then(Value::as_bool).unwrap_or_else(|| {
        low_status.contains("batal") || low_status.contains("cancel")
    });
    let completed = obj.get("completed").and_then(Value::as_bool).unwrap_or_else(|| {
        !cancelled && (low_status.contains("selesai") || low_status.contains("completed"))
    });
    let returned = obj.get("returned").and_then(Value::as_bool).unwrap_or(false);
    let payment_raw = str_field(obj, "payment");
    let payment = if payment_raw.trim().is_empty() {
        "Tidak diketahui".to_string()
    } else {
        payment_raw.trim().to_string()
    };
    let low_pay = payment.to_lowercase();
    let pay = obj
        .get("pay")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| {
            if low_pay.contains("cod") || low_pay.contains("bayar di tempat") {
                "COD".to_string()
            } else if payment == "Tidak diketahui" {
                "Tidak diketahui".to_string()
            } else {
                "Non-COD".to_string()
            }
        });

    Ok(NwbOrder {
        key,
        platform: str_field(obj, "platform"),
        id,
        status,
        raw_status,
        cancelled,
        completed,
        returned,
        created,
        paid: parse_stamp(obj.get("paid")),
        shipped: parse_stamp(obj.get("shipped")),
        delivered: parse_stamp(obj.get("delivered")),
        cancelled_at: parse_stamp(obj.get("cancelledAt")),
        amount,
        refund: json_num(obj.get("refund")),
        seller_voucher: json_num(obj.get("sellerVoucher")),
        payment,
        pay,
        province: str_field(obj, "province"),
        city: str_field(obj, "city"),
        courier: str_field(obj, "courier"),
        buyer: str_field(obj, "buyer"),
        creator: str_field(obj, "creator"),
        channel: str_field(obj, "channel"),
        reason: str_field(obj, "reason"),
        cancel_by: str_field(obj, "cancelBy"),
        items,
    })
}

fn parse_config(v: &Value) -> NwbConfig {
    let mut cfg = NwbConfig::default();
    if let Some(obj) = v.as_object() {
        if let Some(hpp_map) = obj.get("hpp").and_then(Value::as_object) {
            for (key, val) in hpp_map {
                match val {
                    Value::Number(n) => {
                        if let Some(cost) = n.as_f64().filter(|x| x.is_finite()) {
                            cfg.hpp.insert(key.clone(), HppValue::Fixed(cost));
                        }
                    }
                    Value::Array(arr) => {
                        let entries = arr
                            .iter()
                            .filter_map(|e| {
                                let eo = e.as_object()?;
                                let date = eo.get("date").and_then(Value::as_str)?;
                                let cost = eo.get("cost").and_then(Value::as_f64)?;
                                if cost.is_finite() {
                                    Some(HppEntry { date: date.to_string(), cost })
                                } else {
                                    None
                                }
                            })
                            .collect();
                        cfg.hpp.insert(key.clone(), HppValue::History(entries));
                    }
                    _ => {}
                }
            }
        }
        if let Some(fee_map) = obj.get("fees").and_then(Value::as_object) {
            for (platform, val) in fee_map {
                if let Some(rate) = json_opt_num(Some(val)) {
                    cfg.fees.insert(platform.clone(), rate);
                }
            }
        }
        if let Some(pack) = obj.get("pack").and_then(|_| json_opt_num(obj.get("pack"))) {
            cfg.pack = Some(pack);
        }
        if let Some(extra) = obj.get("extra").and_then(|_| json_opt_num(obj.get("extra"))) {
            cfg.extra = Some(extra);
        }
        if let Some(map) = obj.get("mapping").and_then(Value::as_object) {
            for (src, dst) in map {
                if let Some(target) = dst.as_str() {
                    if !target.trim().is_empty() {
                        cfg.mapping.insert(src.clone(), target.to_string());
                    }
                }
            }
        }
    }
    cfg
}

pub fn parse_workspace(v: &Value) -> Result<NwbWorkspace, String> {
    let obj = v.as_object().ok_or_else(|| INVALID_WORKSPACE.to_string())?;
    let version_ok = match obj.get("version") {
        Some(Value::Number(n)) => n.as_f64() == Some(2.0),
        _ => false,
    };
    if !version_ok {
        return Err(INVALID_WORKSPACE.to_string());
    }
    let orders_val = obj
        .get("orders")
        .and_then(Value::as_array)
        .ok_or_else(|| INVALID_WORKSPACE.to_string())?;
    let config_val = obj
        .get("config")
        .and_then(Value::as_object)
        .ok_or_else(|| INVALID_WORKSPACE.to_string())?;
    let hpp_ok = config_val.get("hpp").map(|v| !v.is_null()).unwrap_or(false);
    let mapping_ok = config_val.get("mapping").map(|v| !v.is_null()).unwrap_or(false);
    if !hpp_ok || !mapping_ok {
        return Err(INVALID_WORKSPACE.to_string());
    }
    let orders = orders_val
        .iter()
        .map(parse_order)
        .collect::<Result<Vec<_>, _>>()?;
    let mut seen = HashSet::new();
    for o in &orders {
        if !seen.insert(o.key.clone()) {
            return Err(INVALID_WORKSPACE.to_string());
        }
    }
    let origin = str_field(obj, "origin");
    let diagnostics_len = obj.get("diagnostics").and_then(Value::as_array).map_or(0, |a| a.len());
    let history_len = obj.get("history").and_then(Value::as_array).map_or(0, |a| a.len());
    let config = parse_config(&Value::Object(config_val.clone()));
    Ok(NwbWorkspace {
        version: 2,
        orders,
        config,
        origin: if origin.is_empty() { "Data online".to_string() } else { origin },
        diagnostics_len,
        history_len,
    })
}

pub fn parse_loaded_workspace(value: &Value) -> Result<LoadedWorkspace, String> {
    let obj = value
        .as_object()
        .ok_or_else(|| "Respons server tidak valid.".to_string())?;
    if obj.get("ok").and_then(Value::as_bool) == Some(false) {
        let msg = obj
            .get("error")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Respons server tidak valid.");
        return Err(msg.to_string());
    }
    let ws_val = obj
        .get("workspace")
        .ok_or_else(|| INVALID_WORKSPACE.to_string())?;
    let workspace = parse_workspace(ws_val)?;
    let updated_at = obj
        .get("updated_at")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let bytes = json_opt_num(obj.get("bytes"));
    Ok(LoadedWorkspace {
        workspace,
        updated_at,
        bytes,
    })
}

/// Petakan status HTTP + body Edge Function ke hasil atau pesan Indonesia.
pub fn parse_api_response(status: u16, body: Option<&Value>) -> Result<LoadedWorkspace, String> {
    if status == 401 || status == 403 {
        return Err("Password salah. Periksa kembali lalu coba lagi.".to_string());
    }
    if !(200..300).contains(&status) {
        if let Some(msg) = body
            .and_then(|b| b.get("error"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            return Err(msg.to_string());
        }
        return Err(format!("Server mengembalikan kode {status}."));
    }
    let body = body.ok_or_else(|| format!("Respons server tidak valid (HTTP {status})."))?;
    parse_loaded_workspace(body)
}

pub fn nwb_api_url() -> String {
    format!("{}/nwb-api", NWB_FUNCTION_URL.trim_end_matches('/'))
}

/// Header GET ruang kerja ke Edge Function; password hanya ada di memori/permintaan.
pub fn api_headers(password: &str) -> Vec<(&'static str, String)> {
    vec![
        ("apikey", NWB_PUBLISHABLE_KEY.to_string()),
        ("Authorization", format!("Bearer {}", NWB_PUBLISHABLE_KEY)),
        ("x-nwb-password", password.trim().to_string()),
    ]
}

pub fn build_api_request(password: &str) -> (String, Vec<(&'static str, String)>) {
    (nwb_api_url(), api_headers(password))
}

pub fn product_key(config: &NwbConfig, platform: &str, sku: &str) -> String {
    let raw = format!("{platform}::{sku}");
    config.mapping.get(&raw).cloned().unwrap_or(raw)
}

pub fn item_hpp(config: &NwbConfig, platform: &str, order_day: &str, item: &NwbItem) -> Option<f64> {
    let key = product_key(config, platform, &item.sku);
    match config.hpp.get(&key) {
        Some(HppValue::Fixed(cost)) => Some(*cost),
        Some(HppValue::History(entries)) => entries
            .iter()
            .filter(|e| e.date.as_str() <= order_day)
            .max_by(|a, b| a.date.cmp(&b.date))
            .map(|e| e.cost),
        None => None,
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Financial {
    pub gross: f64,
    pub seller_discount: f64,
    pub net: f64,
    pub units: f64,
    pub covered: f64,
    pub cost: f64,
    pub fee: f64,
    pub pack: f64,
    pub extra: f64,
    pub profit: f64,
    pub known: bool,
}

pub fn financial(order: &NwbOrder, config: &NwbConfig) -> Financial {
    let gross: f64 = order.items.iter().map(|i| i.before).sum();
    let seller_discount: f64 =
        order.items.iter().map(|i| i.seller_discount).sum::<f64>() + order.seller_voucher;
    let net = (gross - seller_discount - order.refund).max(0.0);
    let units: f64 = order.items.iter().map(|i| (i.qty - i.returned).max(0.0)).sum();
    let total_qty: f64 = order.items.iter().map(|i| i.qty).sum();
    let mut covered = 0.0;
    let mut cost = 0.0;
    for item in &order.items {
        match item_hpp(config, &order.platform, &order.created.day, item) {
            Some(h) => {
                covered += item.qty;
                cost += h * item.qty;
            }
            None => {}
        }
    }
    let fee_rate = config.fees.get(&order.platform).copied();
    let fee = net * fee_rate.unwrap_or(0.0) / 100.0;
    let pack = config.pack.unwrap_or(0.0);
    let extra = config.extra.unwrap_or(0.0);
    let profit = net - cost - fee - pack - extra;
    let known = (covered - total_qty).abs() < 1e-9
        && fee_rate.is_some()
        && config.pack.is_some()
        && config.extra.is_some();
    Financial {
        gross,
        seller_discount,
        net,
        units,
        covered,
        cost,
        fee,
        pack,
        extra,
        profit,
        known,
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct NwbMetrics {
    pub orders: usize,
    pub active: usize,
    pub completed: usize,
    pub cancelled: usize,
    pub paid: usize,
    pub returned: usize,
    pub buyer_gross: f64,
    pub buyer_active: f64,
    pub buyer_net: f64,
    pub refund: f64,
    pub cancel_refund: f64,
    pub cancel_value: f64,
    pub qty: f64,
    pub units: f64,
    pub gross: f64,
    pub discount: f64,
    pub seller_net: f64,
    pub cost: f64,
    pub fee: f64,
    pub pack: f64,
    pub extra: f64,
    pub profit: f64,
    pub coverage: f64,
    pub profit_known: bool,
}

pub fn metrics(orders: &[NwbOrder], config: &NwbConfig) -> NwbMetrics {
    let active: Vec<&NwbOrder> = orders.iter().filter(|o| !o.cancelled).collect();
    let cancelled: Vec<&NwbOrder> = orders.iter().filter(|o| o.cancelled).collect();
    let fins: Vec<Financial> = active.iter().map(|o| financial(o, config)).collect();
    let qty: f64 = active
        .iter()
        .map(|o| o.items.iter().map(|i| i.qty).sum::<f64>())
        .sum();
    let covered: f64 = fins.iter().map(|f| f.covered).sum();
    let seller_net: f64 = fins.iter().map(|f| f.net).sum();
    NwbMetrics {
        orders: orders.len(),
        active: active.len(),
        completed: orders.iter().filter(|o| o.completed).count(),
        cancelled: cancelled.len(),
        paid: orders.iter().filter(|o| o.paid.is_some()).count(),
        returned: active.iter().filter(|o| o.returned).count(),
        buyer_gross: orders.iter().map(|o| o.amount).sum(),
        buyer_active: active.iter().map(|o| o.amount).sum(),
        buyer_net: active.iter().map(|o| (o.amount - o.refund).max(0.0)).sum(),
        refund: active.iter().map(|o| o.refund).sum(),
        cancel_refund: cancelled.iter().map(|o| o.refund).sum(),
        cancel_value: cancelled.iter().map(|o| o.amount).sum(),
        qty,
        units: fins.iter().map(|f| f.units).sum(),
        gross: fins.iter().map(|f| f.gross).sum(),
        discount: fins.iter().map(|f| f.seller_discount).sum(),
        seller_net,
        cost: fins.iter().map(|f| f.cost).sum(),
        fee: fins.iter().map(|f| f.fee).sum(),
        pack: fins.iter().map(|f| f.pack).sum(),
        extra: fins.iter().map(|f| f.extra).sum(),
        profit: fins.iter().map(|f| f.profit).sum(),
        coverage: if qty > 0.0 { covered / qty } else { 0.0 },
        profit_known: !active.is_empty() && fins.iter().all(|f| f.known),
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct FunnelCounts {
    pub all: usize,
    pub cancelled: usize,
    pub cancel_other: usize,
    pub cancel_shipping: usize,
    pub active: usize,
    pub returned: usize,
    pub return_goods: usize,
    pub refund: usize,
    pub both: usize,
    pub return_only: usize,
    pub refund_only: usize,
    pub return_unspecified: usize,
    pub pending: usize,
    pub success: usize,
    pub no_return: usize,
    pub cancel_refund: usize,
}

fn shipping_fail_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"(?i)pengiriman(?:\s+paket)?\s+gagal|gagal\s+(?:dikirim|diantar|pengiriman)|delivery\s+failed|failed\s+delivery|return(?:ed)?\s+to\s+sender|paket\s+dikembalikan\s+ke\s+penjual",
        )
        .unwrap_or_else(|_| Regex::new(r"a^").expect("pola fallback valid"))
    })
}

fn is_shipping_cancel(o: &NwbOrder) -> bool {
    if !o.cancelled {
        return false;
    }
    let failed = shipping_fail_regex().is_match(&o.reason);
    let shipped = o.shipped.as_ref().and_then(|s| s.ts);
    let cancelled_ts = o.cancelled_at.as_ref().and_then(|s| s.ts);
    let shipped_ok = match (shipped, cancelled_ts) {
        (Some(_), None) => true,
        (Some(sh), Some(ca)) => sh <= ca,
        (None, _) => false,
    };
    failed || shipped_ok
}

pub fn funnel(orders: &[NwbOrder]) -> FunnelCounts {
    let mut c = FunnelCounts::default();
    for o in orders {
        c.all += 1;
        let has_item_return = o.items.iter().any(|i| i.returned > 0.0);
        let has_refund = o.refund > 0.0;
        let has_return = o.returned || has_item_return || has_refund;
        if o.cancelled {
            c.cancelled += 1;
            if has_refund {
                c.cancel_refund += 1;
            }
            if is_shipping_cancel(o) {
                c.cancel_shipping += 1;
            } else {
                c.cancel_other += 1;
            }
            continue;
        }
        c.active += 1;
        if has_return {
            c.returned += 1;
            let g = has_item_return;
            let r = has_refund;
            if g {
                c.return_goods += 1;
            }
            if r {
                c.refund += 1;
            }
            match (g, r) {
                (true, true) => c.both += 1,
                (true, false) => c.return_only += 1,
                (false, true) => c.refund_only += 1,
                (false, false) => c.return_unspecified += 1,
            }
            continue;
        }
        c.no_return += 1;
        if o.completed {
            c.success += 1;
        } else {
            c.pending += 1;
        }
    }
    c
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProductSummary {
    pub key: String,
    pub name: String,
    pub sku: String,
    pub platform: String,
    pub qty: f64,
    pub ret: f64,
    pub net: f64,
    pub cost: f64,
    pub covered: f64,
    pub profit: f64,
    pub fee_known: bool,
    pub orders: usize,
    pub known: bool,
}

#[derive(Default)]
struct ProductAcc {
    key: String,
    name: String,
    sku: String,
    platform: String,
    qty: f64,
    ret: f64,
    net: f64,
    cost: f64,
    covered: f64,
    profit: f64,
    fee_known: bool,
    orders: HashSet<String>,
}

pub fn products(orders: &[NwbOrder], config: &NwbConfig) -> Vec<ProductSummary> {
    let mut map: HashMap<String, ProductAcc> = HashMap::new();
    for o in orders.iter().filter(|o| !o.cancelled) {
        let f = financial(o, config);
        let base: f64 = o
            .items
            .iter()
            .map(|i| (i.before - i.seller_discount).max(0.0))
            .sum();
        for item in &o.items {
            let key = product_key(config, &o.platform, &item.sku);
            let share = if base > 0.0 {
                (item.before - item.seller_discount).max(0.0) / base
            } else if !o.items.is_empty() {
                1.0 / o.items.len() as f64
            } else {
                0.0
            };
            let revenue = f.net * share;
            let hpp = item_hpp(config, &o.platform, &o.created.day, item);
            let p = map.entry(key.clone()).or_insert_with(|| ProductAcc {
                key,
                name: item.name.clone(),
                sku: item.sku.clone(),
                platform: o.platform.clone(),
                fee_known: true,
                ..Default::default()
            });
            p.fee_known &= config.fees.get(&o.platform).is_some();
            p.qty += item.qty;
            p.ret += item.returned;
            p.net += revenue;
            p.cost += hpp.unwrap_or(0.0) * item.qty;
            if hpp.is_some() {
                p.covered += item.qty;
            }
            p.profit += revenue - hpp.unwrap_or(0.0) * item.qty - (f.fee + f.pack + f.extra) * share;
            p.orders.insert(o.key.clone());
        }
    }
    let mut out: Vec<ProductSummary> = map
        .into_values()
        .map(|p| ProductSummary {
            key: p.key,
            name: p.name,
            sku: p.sku,
            platform: p.platform,
            qty: p.qty,
            ret: p.ret,
            net: p.net,
            cost: p.cost,
            covered: p.covered,
            profit: p.profit,
            fee_known: p.fee_known,
            orders: p.orders.len(),
            known: (p.qty - p.covered).abs() < 1e-9
                && p.fee_known
                && config.pack.is_some()
                && config.extra.is_some(),
        })
        .collect();
    out.sort_by(|a, b| {
        b.net.partial_cmp(&a.net)
            .unwrap_or(Ordering::Equal)
            .then(a.key.cmp(&b.key))
    });
    out
}

pub fn workspace_date_range(orders: &[NwbOrder]) -> (Option<String>, Option<String>) {
    let mut min: Option<&str> = None;
    let mut max: Option<&str> = None;
    for o in orders {
        let day = o.created.day.as_str();
        if day.is_empty() {
            continue;
        }
        if min.map(|m| day < m).unwrap_or(true) {
            min = Some(day);
        }
        if max.map(|m| day > m).unwrap_or(true) {
            max = Some(day);
        }
    }
    (min.map(str::to_string), max.map(str::to_string))
}

pub fn format_bytes(bytes: Option<f64>) -> String {
    match bytes.filter(|b| b.is_finite() && *b >= 0.0) {
        None => "-".to_string(),
        Some(b) if b < 1024.0 => format!("{} B", b.round() as i64),
        Some(b) if b < 1024.0 * 1024.0 => format!("{:.1} KB", b / 1024.0).replace('.', ","),
        Some(b) => format!("{:.1} MB", b / (1024.0 * 1024.0)).replace('.', ","),
    }
}

fn pct_of(part: f64, total: f64) -> f64 {
    if total > 0.0 {
        part / total * 100.0
    } else {
        0.0
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct FunnelStage {
    pub label: &'static str,
    pub count: usize,
    pub pct: f64,
    pub width_pct: f64,
    pub color_var: &'static str,
}

/// Lima tahap funnel pesanan mengikuti web: masuk, lolos batal awal, tidak batal,
/// tanpa retur/refund, berhasil. Lebar bentuk mengikuti proporsi piramida web.
pub fn funnel_stages(f: &FunnelCounts) -> Vec<FunnelStage> {
    let after_other = f.all.saturating_sub(f.cancel_other);
    let stages: [(&'static str, usize, f64, &'static str); 5] = [
        ("Total pesanan masuk", f.all, 100.0, "var(--funnel-1)"),
        ("Setelah batal awal/lainnya", after_other, 84.0, "var(--funnel-2)"),
        ("Pesanan tidak batal", f.active, 68.0, "var(--funnel-3)"),
        ("Tanpa retur / refund", f.no_return, 52.0, "var(--funnel-4)"),
        ("Pesanan berhasil", f.success, 36.0, "var(--funnel-5)"),
    ];
    stages
        .iter()
        .map(|(label, count, width_pct, color_var)| FunnelStage {
            label,
            count: *count,
            pct: pct_of(*count as f64, f.all as f64),
            width_pct: *width_pct,
            color_var,
        })
        .collect()
}

/// Total pembayaran pesanan tidak batal per tanggal order (terurut naik).
pub fn daily_sales(orders: &[NwbOrder]) -> Vec<(String, f64)> {
    let mut map: BTreeMap<String, f64> = BTreeMap::new();
    for o in orders.iter().filter(|o| !o.cancelled) {
        if o.created.day.is_empty() {
            continue;
        }
        *map.entry(o.created.day.clone()).or_insert(0.0) += o.amount;
    }
    map.into_iter().collect()
}

// ---------------------------------------------------------------------------
// Klien HTTP Edge Function
// ---------------------------------------------------------------------------

pub struct NwbApi {
    client: reqwest::Client,
}

impl NwbApi {
    pub fn new() -> Result<Self, String> {
        Ok(Self {
            client: http_client()?,
        })
    }

    pub async fn load_workspace(&self, password: &str) -> Result<LoadedWorkspace, String> {
        let password = password.trim();
        if password.is_empty() {
            return Err("Password akses wajib diisi.".to_string());
        }
        let (url, headers) = build_api_request(password);
        let mut req = self.client.get(&url);
        for (name, value) in headers {
            req = req.header(name, value);
        }
        let resp = req
            .send()
            .await
            .map_err(|e| friendly_error("Gagal memuat ruang kerja NWB", &e))?;
        let status = resp.status().as_u16();
        let text = resp
            .text()
            .await
            .map_err(|e| friendly_error("Gagal membaca respons NWB", &e))?;
        let parsed = if text.trim().is_empty() {
            None
        } else {
            serde_json::from_str::<Value>(&text).ok()
        };
        parse_api_response(status, parsed.as_ref())
    }
}

// ---------------------------------------------------------------------------
// UI
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct NwbSignals {
    password: Signal<String>,
    loading: Signal<bool>,
    error: Signal<Option<String>>,
    loaded: Signal<Option<LoadedWorkspace>>,
}

fn start_load(mut s: NwbSignals) {
    if (s.loading)() {
        return;
    }
    let password = (s.password)().trim().to_string();
    if password.is_empty() {
        s.error.set(Some("Password akses wajib diisi.".to_string()));
        return;
    }
    s.error.set(None);
    s.loading.set(true);
    s.password.set(String::new());
    spawn(async move {
        let result = match NwbApi::new() {
            Ok(api) => api.load_workspace(&password).await,
            Err(err) => Err(err),
        };
        drop(password);
        s.loading.set(false);
        match result {
            Ok(data) => {
                s.error.set(None);
                s.loaded.set(Some(data));
            }
            Err(err) => {
                s.error.set(Some(err));
                s.loaded.set(None);
            }
        }
    });
}

fn logout(mut s: NwbSignals) {
    s.loaded.set(None);
    s.password.set(String::new());
    s.error.set(None);
}

#[component]
pub fn Nwb() -> Element {
    let mut s = NwbSignals {
        password: use_signal(String::new),
        loading: use_signal(|| false),
        error: use_signal(|| None::<String>),
        loaded: use_signal(|| None::<LoadedWorkspace>),
    };
    let loaded_now = (s.loaded)();
    let loading_now = (s.loading)();
    let error_now = (s.error)();

    rsx! {
        div { class: "tool-doc",
            if let Some(loaded) = loaded_now {
                WorkspaceView { loaded: loaded, on_logout: move |_| logout(s) }
            } else if loading_now {
                div { class: "state-panel",
                    div { class: "spinner" }
                    p { "Memuat ruang kerja NWB..." }
                }
            } else {
                div { class: "card doc-card activity-login",
                    div {
                        h2 { class: "activity-title", "Masuk ke ruang kerja" }
                        p { class: "m-note",
                            "Masukkan password akses untuk membaca snapshot NWB terbaru (read-only)."
                        }
                    }
                    form {
                        onsubmit: move |evt| {
                            evt.prevent_default();
                            start_load(s);
                        },
                        label { class: "field", span { class: "field-label", "Password akses" }
                            input { class: "input", r#type: "password", value: "{s.password}",
                                placeholder: "Password", autocomplete: "current-password",
                                oninput: move |evt| s.password.set(evt.value()),
                                onkeydown: move |evt| evt.stop_propagation() }
                        }
                        if let Some(err) = error_now {
                            div { class: "doc-notice err", role: "alert", span { "{err}" } }
                        }
                        div { class: "doc-actions",
                            button { class: "btn btn-primary", r#type: "submit", disabled: loading_now,
                                if loading_now { "Membuka..." } else { "Buka ruang kerja" }
                            }
                            span { class: "m-note",
                                "Password tidak disimpan ke disk dan hanya dipakai untuk permintaan ini."
                            }
                        }
                    }
                }
            }
        }
    }
}

#[derive(Props, Clone, PartialEq)]
struct WorkspaceViewProps {
    loaded: LoadedWorkspace,
    on_logout: EventHandler<()>,
}

#[component]
fn WorkspaceView(props: WorkspaceViewProps) -> Element {
    let loaded = props.loaded;
    let on_logout = props.on_logout;
    let ws = loaded.workspace;
    let m = metrics(&ws.orders, &ws.config);
    let f = funnel(&ws.orders);
    let prods = products(&ws.orders, &ws.config);
    let (min_day, max_day) = workspace_date_range(&ws.orders);
    let range_text = match (min_day, max_day) {
        (Some(a), Some(b)) => format!("{a} s.d. {b}"),
        _ => "tidak ada tanggal order".to_string(),
    };
    let updated_text = loaded.updated_at.clone().unwrap_or_else(|| "-".to_string());
    let bytes_text = format_bytes(loaded.bytes);
    let title_meta = format!(
        "Diperbarui {} | ukuran {} | sumber {} | {} pesanan | rentang {} | riwayat impor {} | diagnostik {}",
        updated_text,
        bytes_text,
        ws.origin,
        format_int_dots(m.orders as i64),
        range_text,
        format_int_dots(ws.history_len as i64),
        format_int_dots(ws.diagnostics_len as i64)
    );

    let profit_value = if m.profit_known {
        format_rp(m.profit)
    } else {
        "-".to_string()
    };
    let profit_sub = if m.profit_known {
        format!(
            "Margin {} | pembanding HPP lengkap",
            format_pct(pct_of(m.profit, m.seller_net))
        )
    } else {
        format!(
            "HPP {} | asumsi biaya belum lengkap",
            format_pct(m.coverage * 100.0)
        )
    };
    let avg_active = if m.active > 0 {
        m.buyer_active / m.active as f64
    } else {
        0.0
    };
    let cards: Vec<(String, String, String, &'static str)> = vec![
        (
            "Pesanan Unik".to_string(),
            format_int_dots(m.orders as i64),
            format!(
                "{} selesai | {} batal | {} dibayar",
                format_int_dots(m.completed as i64),
                format_int_dots(m.cancelled as i64),
                format_int_dots(m.paid as i64)
            ),
            "var(--chart-1)",
        ),
        (
            "Pembayaran Tidak Batal".to_string(),
            format_rp(m.buyer_active),
            format!(
                "Total semua status {} | pembatalan {}",
                format_rp(m.buyer_gross),
                format_rp(m.cancel_value)
            ),
            "var(--chart-6)",
        ),
        (
            "Unit Bersih".to_string(),
            format_int_dots(m.units.round() as i64),
            format!(
                "{} unit sebelum retur | {} pesanan retur aktif",
                format_int_dots(m.qty.round() as i64),
                format_int_dots(m.returned as i64)
            ),
            "var(--chart-1)",
        ),
        (
            "Pengembalian Dana".to_string(),
            format_rp(m.refund),
            format!(
                "Refund batal {} | nilai retur terpisah",
                format_rp(m.cancel_refund)
            ),
            "var(--chart-4)",
        ),
        (
            "Perkiraan Laba".to_string(),
            profit_value,
            profit_sub,
            if m.profit_known && m.profit < 0.0 { "var(--chart-4)" } else { "var(--chart-2)" },
        ),
        (
            "Pendapatan Penjual".to_string(),
            format_rp(m.seller_net),
            format!(
                "Kotor {} | diskon {}",
                format_rp(m.gross),
                format_rp(m.discount)
            ),
            "var(--chart-2)",
        ),
        (
            "HPP Tercatat".to_string(),
            format_rp(m.cost),
            format!(
                "Cakupan {} | biaya layanan {}",
                format_pct(m.coverage * 100.0),
                format_rp(m.fee)
            ),
            "var(--chart-3)",
        ),
        (
            "Rata-rata Pesanan".to_string(),
            format_rp(avg_active),
            format!(
                "Dari {} pesanan tidak batal | {} COD",
                format_int_dots(m.active as i64),
                format_int_dots(ws.orders.iter().filter(|o| o.pay == "COD" && !o.cancelled).count() as i64)
            ),
            "var(--chart-5)",
        ),
    ];

    let funnel_rows: Vec<(&str, usize)> = vec![
        ("Total pesanan masuk", f.all),
        ("Total batal", f.cancelled),
        ("Batal awal / lainnya", f.cancel_other),
        ("Batal terkait pengiriman", f.cancel_shipping),
        ("Retur / pengembalian dana tidak batal", f.returned),
        ("Ada barang diretur", f.return_goods),
        ("Ada nominal pengembalian dana", f.refund),
        ("Belum selesai tanpa retur", f.pending),
        ("Pesanan berhasil", f.success),
    ];
    let funnel_stage_rows = funnel_stages(&f);
    let produk_tampil = prods.iter().take(25).cloned().collect::<Vec<_>>();
    let produk_more = prods.len().saturating_sub(25);
    let produk_more_note = format!("Menampilkan 25 produk teratas dari {} produk.", prods.len());
    let produk_max_net = produk_tampil
        .iter()
        .map(|p| p.net.abs())
        .fold(0.0_f64, f64::max)
        .max(1.0);

    let daily = daily_sales(&ws.orders);
    let daily_tail_start = daily.len().saturating_sub(21);
    let daily_tail = daily[daily_tail_start..].to_vec();
    let daily_values: Vec<f64> = daily_tail.iter().map(|(_, v)| *v).collect();
    let daily_bars = vertical_bars(&daily_values, 620.0, 130.0, 6.0);
    let daily_max = daily_values.iter().fold(0.0_f64, |acc, v| acc.max(*v));
    let daily_x_labels: Vec<(f64, String)> = {
        let n = daily_bars.len();
        let picks: Vec<usize> = if n == 0 {
            Vec::new()
        } else if n == 1 {
            vec![0]
        } else {
            vec![0, n / 2, n - 1]
        };
        picks
            .into_iter()
            .filter_map(|i| {
                let bar = daily_bars.get(i)?;
                let (day, _) = daily_tail.get(i)?;
                let short = day.get(5..).unwrap_or(day).to_string();
                Some((bar.x + bar.w / 2.0 + 10.0, short))
            })
            .collect()
    };

    let mut platform_acc: BTreeMap<String, (f64, usize)> = BTreeMap::new();
    let mut status_acc: BTreeMap<String, usize> = BTreeMap::new();
    for o in ws.orders.iter() {
        if !o.cancelled {
            let entry = platform_acc.entry(o.platform.clone()).or_insert((0.0, 0));
            entry.0 += o.amount;
            entry.1 += 1;
        }
        let status_key = if o.status.is_empty() {
            "Tidak diketahui".to_string()
        } else {
            o.status.clone()
        };
        *status_acc.entry(status_key).or_insert(0) += 1;
    }
    let mut platform_rows: Vec<(String, f64, usize)> = platform_acc
        .into_iter()
        .map(|(k, (amount, count))| (k, amount, count))
        .collect();
    platform_rows.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(Ordering::Equal).then(a.0.cmp(&b.0)));
    let platform_values: Vec<f64> = platform_rows.iter().map(|r| r.1).collect();
    let (platform_arcs, platform_circ) = donut_arcs(&platform_values, 42.0);
    let platform_donut: Vec<(String, f64, f64, f64, &'static str, String, usize)> = platform_arcs
        .iter()
        .filter_map(|arc| {
            let (name, amount, count) = platform_rows.get(arc.index)?;
            Some((
                name.clone(),
                arc.pct,
                arc.len,
                arc.offset,
                chart_color(arc.index),
                format_rp(*amount),
                *count,
            ))
        })
        .collect();
    let mut status_rows: Vec<(String, usize)> = status_acc.into_iter().collect();
    status_rows.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let status_total = ws.orders.len().max(1) as f64;

    rsx! {
        div { class: "card doc-card activity-head",
            div { class: "activity-user",
                div {
                    div { class: "activity-name", "Ringkasan Bisnis" }
                    div { class: "m-note", "{title_meta}" }
                    div { class: "m-note",
                        "Snapshot read-only; tanpa impor data, ubah HPP/pengaturan, ekspor, atau simpan cloud."
                    }
                }
            }
            div { class: "doc-actions",
                button { class: "btn btn-secondary btn-sm", r#type: "button", onclick: move |_| on_logout.call(()),
                    "Keluar"
                }
            }
        }

        div { class: "summary-grid",
            for (i, (label, value, sub, accent)) in cards.iter().enumerate() {
                div { key: "{i}", class: "card summary-card kpi-accent", style: "border-left-color: {accent}",
                    div { class: "summary-label", "{label}" }
                    div { class: "summary-value", "{value}" }
                    div { class: "m-note", "{sub}" }
                }
            }
        }

        div { class: "card m-section",
            h3 { class: "m-section-title",
                "Alur Pesanan"
                span { class: "m-section-hint", " (5 tahap, % dari total pesanan masuk)" }
            }
            if ws.orders.is_empty() {
                div { class: "m-note", "Ruang kerja kosong (0 pesanan)." }
            } else {
                div { class: "funnel-visual",
                    for stage in funnel_stage_rows.iter() {
                        div { key: "{stage.label}", class: "funnel-stage",
                            style: "--f-color: {stage.color_var}; width: {stage.width_pct:.0}%;",
                            title: "{stage.label}: {format_int_dots(stage.count as i64)} pesanan ({format_pct(stage.pct)})",
                            span { class: "funnel-stage-label", "{stage.label}" }
                            strong { "{format_int_dots(stage.count as i64)}" }
                            span { class: "funnel-rate", "{format_pct(stage.pct)}" }
                        }
                    }
                }
                div { class: "m-note", "Total batal {format_int_dots(f.cancelled as i64)} pesanan: {format_int_dots(f.cancel_other as i64)} batal awal/lainnya dan {format_int_dots(f.cancel_shipping as i64)} terkait pengiriman." }
                div { class: "table-wrap",
                    table { class: "data-table",
                        thead {
                            tr {
                                th { scope: "col", "Tahap" }
                                th { scope: "col", "Jumlah Pesanan" }
                                th { scope: "col", "Persentase" }
                            }
                        }
                        tbody {
                            for (nama, jumlah) in funnel_rows.iter() {
                                tr { key: "{nama}",
                                    td { "{nama}" }
                                    td { class: "num", "{format_int_dots(*jumlah as i64)}" }
                                    td { class: "num", "{format_pct(pct_of(*jumlah as f64, f.all as f64))}" }
                                }
                            }
                        }
                    }
                }
            }
        }

        div { class: "card m-section",
            h3 { class: "m-section-title",
                "Tren Penjualan Harian"
                span { class: "m-section-hint", " (pembayaran pesanan tidak batal per tanggal order)" }
            }
            if daily_tail.is_empty() {
                div { class: "m-note", "Belum ada pesanan tidak batal untuk grafik tren." }
            } else {
                div { class: "chart-scroll",
                    svg { class: "chart-svg", view_box: "0 0 640 175", role: "img",
                        title { "Grafik tren penjualan harian" }
                        for (i, bar) in daily_bars.iter().enumerate() {
                            {
                                let (day, amount) = daily_tail.get(i).cloned().unwrap_or((String::new(), 0.0));
                                let tip = format!("{day}: {}", format_rp(amount));
                                rsx! {
                                    g { key: "{day}",
                                        rect { x: "{bar.x + 10.0:.1}", y: "{bar.y + 14.0:.1}", width: "{bar.w:.1}", height: "{bar.h:.1}", rx: "3", fill: "var(--chart-1)",
                                            title { "{tip}" }
                                        }
                                    }
                                }
                            }
                        }
                        line { x1: "10", y1: "144", x2: "630", y2: "144", stroke: "var(--border)", stroke_width: "1" }
                        text { x: "10", y: "12", class: "chart-axis-text", "Maks {format_rp_compact(daily_max)}" }
                        for (x, label) in daily_x_labels.iter() {
                            text { x: "{x:.1}", y: "164", text_anchor: "middle", class: "chart-axis-text", "{label}" }
                        }
                    }
                }
                if daily.len() > 21 {
                    div { class: "m-note", "Menampilkan 21 hari terakhir dari {daily.len()} hari bertransaksi." }
                }
            }
        }

        div { class: "m-grid-2",
            div { class: "card m-section",
                h3 { class: "m-section-title",
                    "Ringkasan Produk"
                    span { class: "m-section-hint", " (urut pendapatan penjual)" }
                }
                if produk_tampil.is_empty() {
                    div { class: "m-note", "Tidak ada produk dari pesanan tidak batal." }
                } else {
                    div { class: "table-wrap",
                        table { class: "data-table",
                            thead {
                                tr {
                                    th { scope: "col", "SKU" }
                                    th { scope: "col", "Produk" }
                                    th { scope: "col", "Qty" }
                                    th { scope: "col", "Retur" }
                                    th { scope: "col", "Pendapatan" }
                                    th { scope: "col", "HPP" }
                                    th { scope: "col", "Laba" }
                                }
                            }
                            tbody {
                                for p in produk_tampil.iter() {
                                    {
                                        let net_pct = (p.net.max(0.0) / produk_max_net * 100.0).clamp(0.0, 100.0);
                                        let profit_class = if p.known && p.profit < 0.0 { "num val-danger" } else if p.known && p.profit > 0.0 { "num val-success" } else { "num" };
                                        let ret_class = if p.ret > 0.0 { "num val-danger" } else { "num" };
                                        let cov_class = if p.covered < p.qty { "num val-danger" } else { "num" };
                                        rsx! {
                                            tr { key: "{p.key}",
                                                td { class: "cap-cell", title: "{p.key}", "{p.key}" }
                                                td { class: "cap-cell", title: "{p.name}", "{p.name}" }
                                                td { class: "num", "{format_int_dots(p.qty.round() as i64)}" }
                                                td { class: "{ret_class}", "{format_int_dots(p.ret.round() as i64)}" }
                                                td { class: "num",
                                                    div { class: "cell-bar",
                                                        span { class: "m-hbar-track",
                                                            i { style: "width: {net_pct:.1}%" }
                                                        }
                                                        span { "{format_rp(p.net)}" }
                                                    }
                                                }
                                                td { class: "{cov_class}", "{format_pct(pct_of(p.covered, p.qty))}" }
                                                td { class: "{profit_class}",
                                                    if p.known {
                                                        {format_rp(p.profit)}
                                                    } else {
                                                        "Belum lengkap"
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
                h3 { class: "m-section-title", "Marketplace & Status Pesanan" }
                if platform_donut.is_empty() {
                    div { class: "m-note", "Tidak ada pesanan tidak batal." }
                } else {
                    div { class: "donut-wrap",
                        svg { class: "donut-svg", view_box: "0 0 120 120", role: "img",
                            title { "Komposisi pembayaran per marketplace" }
                            circle { cx: "60", cy: "60", r: "42", fill: "none", stroke: "var(--muted)", stroke_width: "16" }
                            for seg in platform_donut.iter() {
                                circle {
                                    key: "{seg.0}",
                                    cx: "60", cy: "60", r: "42", fill: "none",
                                    stroke: "{seg.4}", stroke_width: "16",
                                    stroke_dasharray: "{seg.2:.2} {platform_circ:.2}",
                                    stroke_dashoffset: "{-seg.3:.2}",
                                    transform: "rotate(-90 60 60)"
                                }
                            }
                            text { x: "60", y: "56", text_anchor: "middle", class: "donut-center-label", "Marketplace" }
                            text { x: "60", y: "72", text_anchor: "middle", class: "donut-center-value", "{platform_donut.len()} kanal" }
                        }
                        div { class: "donut-legend",
                            for (nama, pct, _len, _offset, color, amount_text, count) in platform_donut.iter() {
                                div { key: "{nama}", class: "donut-legend-row",
                                    i { style: "background: {color}" }
                                    span { class: "cap-cell", title: "{nama}", "{nama} · {count} pesanan" }
                                    strong { "{format_pct(*pct)} · {amount_text}" }
                                }
                            }
                        }
                    }
                }
                div { class: "m-note", "Status pesanan:" }
                div { class: "table-wrap",
                    table { class: "data-table",
                        thead {
                            tr {
                                th { scope: "col", "Status" }
                                th { scope: "col", "Jumlah" }
                                th { scope: "col", "Persentase" }
                            }
                        }
                        tbody {
                            for (nama, jumlah) in status_rows.iter() {
                                tr { key: "{nama}",
                                    td { "{nama}" }
                                    td { class: "num", "{format_int_dots(*jumlah as i64)}" }
                                    td { class: "num", "{format_pct(pct_of(*jumlah as f64, status_total))}" }
                                }
                            }
                        }
                    }
                }
            }
        }

        div { class: "m-note",
            "Metrik mengikuti mesin NWB V2: pesanan unik per platform+ID, pembayaran tidak batal, unit bersih setelah retur, pengembalian dana, dan perkiraan laba bila HPP/biaya lengkap. Filter tanggal/SKU/pencarian lanjutan tidak tersedia di desktop."
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample_workspace() -> Value {
        json!({
            "version": 2,
            "origin": "Data uji",
            "diagnostics": [{"source": "a.xlsx"}],
            "history": [{"file": "a.xlsx", "added": 2}],
            "config": {
                "hpp": {
                    "TikTok::SKU-A": 10000,
                    "TikTok::SKU-B": 5000,
                    "Shopee::SKU-B": [{"date": "2026-01-01", "cost": 5000}, {"date": "2026-01-10", "cost": 7000}]
                },
                "fees": {"TikTok": 5, "Shopee": 8},
                "pack": 1000,
                "extra": 500,
                "mapping": {}
            },
            "orders": [
                {
                    "key": "TikTok::1", "platform": "TikTok", "id": "1",
                    "status": "Selesai", "rawStatus": "Completed",
                    "cancelled": false, "completed": true, "returned": false,
                    "created": {"day": "2026-01-05", "hour": 10, "ts": 100},
                    "paid": {"day": "2026-01-05", "hour": 10, "ts": 101},
                    "amount": 100000, "refund": 0, "sellerVoucher": 2000,
                    "payment": "COD", "pay": "COD", "province": "Jawa Barat", "buyer": "B-1",
                    "items": [
                        {"sku": "SKU-A", "name": "Produk A", "variation": "Default", "qty": 2, "returned": 0, "before": 40000, "after": 36000, "sellerDiscount": 4000, "platformDiscount": 0, "refund": 0},
                        {"sku": "SKU-B", "name": "Produk B", "variation": "Default", "qty": 1, "returned": 0, "before": 20000, "after": 18000, "sellerDiscount": 2000, "platformDiscount": 0, "refund": 0}
                    ]
                },
                {
                    "key": "Shopee::2", "platform": "Shopee", "id": "2",
                    "status": "Selesai", "rawStatus": "Selesai",
                    "cancelled": false, "completed": true, "returned": true,
                    "created": {"day": "2026-01-12", "hour": 9, "ts": 200},
                    "amount": 50000, "refund": 15000, "sellerVoucher": 0,
                    "payment": "Transfer Bank", "pay": "Non-COD", "buyer": "B-2",
                    "items": [
                        {"sku": "SKU-B", "name": "Produk B", "variation": "Default", "qty": 3, "returned": 1, "before": 60000, "after": 55000, "sellerDiscount": 5000, "refund": 15000}
                    ]
                },
                {
                    "key": "TikTok::3", "platform": "TikTok", "id": "3",
                    "status": "Batal", "rawStatus": "Cancelled",
                    "cancelled": true, "completed": false, "returned": false,
                    "created": {"day": "2026-01-13", "hour": 11, "ts": 300},
                    "amount": 30000, "refund": 0, "reason": "Pembeli membatalkan", "cancelBy": "Pembeli",
                    "payment": "COD", "pay": "COD",
                    "items": [
                        {"sku": "SKU-A", "name": "Produk A", "variation": "Default", "qty": 1, "returned": 0, "before": 30000, "sellerDiscount": 0}
                    ]
                }
            ]
        })
    }

    fn sample_loaded() -> Value {
        json!({
            "ok": true,
            "updated_at": "2026-01-15T03:00:00+00:00",
            "bytes": 2048,
            "workspace": sample_workspace()
        })
    }

    #[test]
    fn api_request_uses_edge_function_url_and_password_header() {
        assert_eq!(nwb_api_url(), "https://iyraamxkrygtzsqkvnqz.supabase.co/functions/v1/nwb-api");
        let (url, headers) = build_api_request("  rahasia  ");
        assert!(url.ends_with("/nwb-api"));
        let get = |name: &str| headers.iter().find(|(k, _)| *k == name).map(|(_, v)| v.clone());
        assert_eq!(get("apikey").as_deref(), Some(NWB_PUBLISHABLE_KEY));
        assert_eq!(get("Authorization").as_deref(), Some(format!("Bearer {NWB_PUBLISHABLE_KEY}").as_str()));
        assert_eq!(get("x-nwb-password").as_deref(), Some("rahasia"));
    }

    #[test]
    fn api_error_mapping_handles_wrong_password_network_and_invalid_body() {
        let err = parse_api_response(401, Some(&json!({"error": "unauthorized"}))).expect_err("401");
        assert!(err.contains("Password salah"));
        let err = parse_api_response(403, None).expect_err("403");
        assert!(err.contains("Password salah"));
        let err = parse_api_response(500, Some(&json!({"error": "Server sibuk"}))).expect_err("500");
        assert_eq!(err, "Server sibuk");
        let err = parse_api_response(502, None).expect_err("502");
        assert_eq!(err, "Server mengembalikan kode 502.");
        let err = parse_api_response(200, None).expect_err("200 kosong");
        assert!(err.contains("Respons server tidak valid"));
        let err = parse_api_response(200, Some(&json!({"ok": false, "error": "Password salah."}))).expect_err("ok false");
        assert_eq!(err, "Password salah.");
    }

    #[test]
    fn invalid_workspace_is_rejected() {
        for bad in [
            json!({"ok": true}),
            json!({"ok": true, "workspace": {"version": 1, "orders": [], "config": {"hpp": {}, "mapping": {}}}}),
            json!({"ok": true, "workspace": {"version": 2, "orders": [], "config": {"hpp": {}}}}),
            json!({"ok": true, "workspace": {"version": 2, "orders": [{"key": "a", "id": "1", "created": {"day": "2026-01-01"}, "items": [], "amount": "x"}], "config": {"hpp": {}, "mapping": {}}}}),
            json!({"ok": true, "workspace": {"version": 2, "orders": [
                {"key": "dup", "id": "1", "created": {"day": "2026-01-01"}, "items": [], "amount": 1},
                {"key": "dup", "id": "2", "created": {"day": "2026-01-01"}, "items": [], "amount": 2}
            ], "config": {"hpp": {}, "mapping": {}}}}),
        ] {
            let err = parse_loaded_workspace(&bad).expect_err("harus invalid");
            assert_eq!(err, INVALID_WORKSPACE);
        }
    }

    #[test]
    fn loaded_workspace_parses_metadata_and_config() {
        let loaded = parse_loaded_workspace(&sample_loaded()).expect("valid");
        assert_eq!(loaded.updated_at.as_deref(), Some("2026-01-15T03:00:00+00:00"));
        assert_eq!(loaded.bytes, Some(2048.0));
        let ws = &loaded.workspace;
        assert_eq!(ws.version, 2);
        assert_eq!(ws.orders.len(), 3);
        assert_eq!(ws.origin, "Data uji");
        assert_eq!(ws.history_len, 1);
        assert_eq!(ws.diagnostics_len, 1);
        assert_eq!(ws.config.fees.get("TikTok"), Some(&5.0));
        assert_eq!(ws.config.pack, Some(1000.0));
        assert_eq!(ws.config.extra, Some(500.0));
        assert_eq!(ws.orders[0].pay, "COD");
        assert!(ws.orders[0].completed);
        assert!(ws.orders[2].cancelled);
        assert_eq!(ws.orders[1].items[0].returned, 1.0);
    }

    #[test]
    fn hpp_lookup_uses_fixed_number_or_history_by_order_day() {
        let ws = parse_workspace(&sample_workspace()).expect("valid");
        let cfg = &ws.config;
        let item_a = &ws.orders[0].items[0];
        assert_eq!(item_hpp(cfg, "TikTok", "2026-01-05", item_a), Some(10000.0));
        let item_b = &ws.orders[0].items[1];
        assert_eq!(item_hpp(cfg, "Shopee", "2026-01-05", item_b), Some(5000.0));
        assert_eq!(item_hpp(cfg, "Shopee", "2026-01-10", item_b), Some(7000.0));
        assert_eq!(item_hpp(cfg, "Shopee", "2025-12-31", item_b), None);
        let mut mapped = cfg.clone();
        mapped.mapping.insert("TikTok::SKU-A".to_string(), "Shopee::SKU-B".to_string());
        assert_eq!(item_hpp(&mapped, "TikTok", "2026-01-12", item_a), Some(7000.0));
    }

    #[test]
    fn financial_follows_engine_formula() {
        let ws = parse_workspace(&sample_workspace()).expect("valid");
        let f = financial(&ws.orders[0], &ws.config);
        assert_eq!(f.gross, 60000.0);
        assert_eq!(f.seller_discount, 8000.0); // 4000 + 2000 item + 2000 voucher
        assert_eq!(f.net, 52000.0);
        assert_eq!(f.units, 3.0);
        assert_eq!(f.covered, 3.0);
        assert_eq!(f.cost, 25000.0); // SKU-A 2*10000 + SKU-B 1*5000
        assert_eq!(f.fee, 2600.0); // 52000 * 5%
        assert_eq!(f.pack, 1000.0);
        assert_eq!(f.extra, 500.0);
        assert_eq!(f.profit, 22900.0); // 52000 - 25000 - 2600 - 1000 - 500
        assert!(f.known);

        let f2 = financial(&ws.orders[1], &ws.config);
        assert_eq!(f2.gross, 60000.0);
        assert_eq!(f2.net, 40000.0); // 60000 - 5000 - 15000
        assert_eq!(f2.units, 2.0);
        assert_eq!(f2.cost, 21000.0); // 3 * 7000 (history 10 Jan <= 12 Jan)
        assert_eq!(f2.fee, 3200.0); // 8%
        assert_eq!(f2.profit, 14300.0); // 40000 - 21000 - 3200 - 1000 - 500
        assert!(f2.known);
    }

    #[test]
    fn metrics_matches_engine_calculations() {
        let ws = parse_workspace(&sample_workspace()).expect("valid");
        let m = metrics(&ws.orders, &ws.config);
        assert_eq!(m.orders, 3);
        assert_eq!(m.active, 2);
        assert_eq!(m.completed, 2);
        assert_eq!(m.cancelled, 1);
        assert_eq!(m.paid, 1);
        assert_eq!(m.returned, 1);
        assert_eq!(m.buyer_gross, 180000.0);
        assert_eq!(m.buyer_active, 150000.0);
        assert_eq!(m.buyer_net, 135000.0);
        assert_eq!(m.refund, 15000.0);
        assert_eq!(m.cancel_refund, 0.0);
        assert_eq!(m.cancel_value, 30000.0);
        assert_eq!(m.qty, 6.0); // 2+1+3
        assert_eq!(m.units, 5.0); // 3+2
        assert_eq!(m.gross, 120000.0);
        assert_eq!(m.discount, 13000.0);
        assert_eq!(m.seller_net, 92000.0);
        assert_eq!(m.cost, 46000.0);
        assert_eq!(m.fee, 5800.0);
        assert_eq!(m.profit, 37200.0);
        assert!((m.coverage - 1.0).abs() < 1e-9);
        assert!(m.profit_known);

        let mut no_cost = ws.config.clone();
        no_cost.hpp.remove("TikTok::SKU-A");
        let m2 = metrics(&ws.orders, &no_cost);
        assert!(!m2.profit_known);
        assert!((m2.coverage - 4.0 / 6.0).abs() < 1e-9);
    }

    #[test]
    fn funnel_counts_match_engine_categories() {
        let ws = parse_workspace(&sample_workspace()).expect("valid");
        let f = funnel(&ws.orders);
        assert_eq!(f.all, 3);
        assert_eq!(f.cancelled, 1);
        assert_eq!(f.cancel_other, 1);
        assert_eq!(f.cancel_shipping, 0);
        assert_eq!(f.active, 2);
        assert_eq!(f.returned, 1);
        assert_eq!(f.return_goods, 1);
        assert_eq!(f.refund, 1);
        assert_eq!(f.both, 1);
        assert_eq!(f.no_return, 1);
        assert_eq!(f.success, 1);
        assert_eq!(f.pending, 0);
        assert_eq!(f.cancel_refund, 0);
    }

    #[test]
    fn funnel_detects_shipping_cancel() {
        let mut ws = parse_workspace(&sample_workspace()).expect("valid");
        ws.orders[2].reason = "Paket dikembalikan ke penjual".to_string();
        let f = funnel(&ws.orders);
        assert_eq!(f.cancel_shipping, 1);
        assert_eq!(f.cancel_other, 0);
    }

    #[test]
    fn products_aggregate_active_orders_and_mapping() {
        let ws = parse_workspace(&sample_workspace()).expect("valid");
        let prods = products(&ws.orders, &ws.config);
        assert_eq!(prods.len(), 3);
        let a = prods.iter().find(|p| p.sku == "SKU-A").expect("SKU-A");
        assert_eq!(a.platform, "TikTok");
        assert_eq!(a.qty, 2.0);
        assert_eq!(a.orders, 1);
        assert!((a.net - 52000.0 * (36000.0 / 54000.0)).abs() < 1e-6);
        assert!((a.profit - (52000.0 * (36000.0 / 54000.0) - 20000.0 - 4100.0 * (36000.0 / 54000.0))).abs() < 1e-6);
        assert!(a.known);
        let b1 = prods.iter().find(|p| p.platform == "TikTok" && p.sku == "SKU-B").expect("TikTok SKU-B");
        assert_eq!(b1.qty, 1.0);
        let b2 = prods.iter().find(|p| p.platform == "Shopee" && p.sku == "SKU-B").expect("Shopee SKU-B");
        assert_eq!(b2.qty, 3.0);
        assert_eq!(b2.ret, 1.0);
        assert!((b2.net - 40000.0).abs() < 1e-6);
        assert!(b2.known);

        let mut cfg = ws.config.clone();
        cfg.mapping.insert("TikTok::SKU-B".to_string(), "SKU-B".to_string());
        cfg.mapping.insert("Shopee::SKU-B".to_string(), "SKU-B".to_string());
        let merged = products(&ws.orders, &cfg);
        let bu = merged.iter().find(|p| p.sku == "SKU-B").expect("merged");
        assert_eq!(bu.qty, 4.0);
        assert_eq!(bu.orders, 2);
    }

    #[test]
    fn date_range_and_bytes_formatting() {
        let ws = parse_workspace(&sample_workspace()).expect("valid");
        assert_eq!(
            workspace_date_range(&ws.orders),
            (Some("2026-01-05".to_string()), Some("2026-01-13".to_string()))
        );
        assert_eq!(workspace_date_range(&[]), (None, None));
        assert_eq!(format_bytes(Some(512.0)), "512 B");
        assert_eq!(format_bytes(Some(2048.0)), "2,0 KB");
        assert_eq!(format_bytes(Some(2_097_152.0)), "2,0 MB");
        assert_eq!(format_bytes(None), "-");
    }

    #[test]
    fn funnel_stages_follow_five_step_pyramid_and_percentages() {
        let ws = parse_workspace(&sample_workspace()).expect("valid");
        let f = funnel(&ws.orders);
        let stages = funnel_stages(&f);
        assert_eq!(stages.len(), 5);
        assert_eq!(stages[0].label, "Total pesanan masuk");
        assert_eq!(stages[0].count, 3);
        assert!((stages[0].pct - 100.0).abs() < 1e-6);
        assert_eq!(stages[1].count, 2, "setelah batal awal/lainnya");
        assert_eq!(stages[2].count, 2, "tidak batal");
        assert_eq!(stages[3].count, 1, "tanpa retur/refund");
        assert_eq!(stages[4].count, 1, "berhasil");
        assert!((stages[4].pct - 100.0 / 3.0).abs() < 1e-6);
        assert!(stages.windows(2).all(|w| w[0].width_pct > w[1].width_pct));
        assert_eq!(stages[4].color_var, "var(--funnel-5)");

        let empty = funnel_stages(&FunnelCounts::default());
        assert!(empty.iter().all(|s| s.count == 0 && s.pct == 0.0));
    }

    #[test]
    fn daily_sales_sums_active_orders_by_day() {
        let ws = parse_workspace(&sample_workspace()).expect("valid");
        let daily = daily_sales(&ws.orders);
        assert_eq!(
            daily,
            vec![
                ("2026-01-05".to_string(), 100000.0),
                ("2026-01-12".to_string(), 50000.0),
            ],
            "pesanan batal tanggal 13 tidak dihitung"
        );
        assert!(daily_sales(&[]).is_empty());
    }
}
