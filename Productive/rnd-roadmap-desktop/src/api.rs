use std::time::Duration;

use crate::config::{GAS_URL, SUPABASE_ANON_KEY, SUPABASE_URL, WRITE_TOKEN};
use crate::model::Project;
use serde_json::{json, Value};

pub const HTTP_TIMEOUT_SECS: u64 = 30;

/// Klien HTTP bersama: semua panggilan jaringan wajib punya batas waktu agar UI tidak menggantung.
pub fn http_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(HTTP_TIMEOUT_SECS))
        .build()
        .map_err(|e| format!("Gagal menyiapkan klien HTTP: {e}"))
}

pub fn parse_project_rows(v: Value) -> Result<Vec<Project>, String> {
    let rows = match v {
        Value::Array(rows) => rows,
        Value::Null => return Ok(Vec::new()),
        _ => return Err("Format data roadmap tidak valid: respons bukan array".into()),
    };

    let mut projects = Vec::with_capacity(rows.len());
    for (i, row) in rows.into_iter().enumerate() {
        let obj = row.as_object().ok_or_else(|| {
            format!("Baris data roadmap ke-{} tidak valid (bukan objek)", i + 1)
        })?;

        let data_value = match obj.get("data") {
            Some(Value::Array(items)) => items.first(),
            Some(other) => Some(other),
            None => None,
        };
        let data = data_value
            .and_then(Value::as_object)
            .ok_or_else(|| format!("Data proyek pada baris ke-{} tidak valid atau kosong", i + 1))?;

        let row_id = obj
            .get("id")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let data_id = data
            .get("id")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let id = row_id.or(data_id).ok_or_else(|| {
            format!("Data proyek pada baris ke-{} tidak memiliki id", i + 1)
        })?;

        let mut merged = data.clone();
        merged.insert("id".into(), Value::String(id.to_string()));
        let project: Project = serde_json::from_value(Value::Object(merged))
            .map_err(|e| format!("Gagal membaca data proyek '{id}': {e}"))?;
        projects.push(project);
    }
    Ok(projects)
}

pub fn sync_payload(rows: &[(String, Project)], deletes: &[String], token: &str) -> Value {
    let rows: Vec<Value> = rows
        .iter()
        .map(|(id, project)| json!({ "id": id, "data": project }))
        .collect();
    json!({
        "action": "sync",
        "token": token,
        "payload": { "rows": rows, "deletes": deletes }
    })
}

pub fn check_sync_response(status: u16, body: &str) -> Result<(), String> {
    if !(200..300).contains(&status) {
        return Err(format!("Gagal menyimpan roadmap ({status})"));
    }
    let trimmed = body.trim();
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("<!doctype") || lower.starts_with("<html") {
        return Err("Respons simpan berupa halaman HTML, bukan JSON".into());
    }
    let parsed: Value = serde_json::from_str(trimmed)
        .map_err(|_| "Respons simpan bukan JSON yang valid".to_string())?;
    if parsed.get("success") == Some(&Value::Bool(false)) {
        let message = parsed
            .get("error")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Gagal menyimpan roadmap");
        return Err(message.to_string());
    }
    Ok(())
}

pub async fn load_projects(client: &reqwest::Client) -> Result<Vec<Project>, String> {
    let url = format!(
        "{}/rest/v1/rnd_roadmap?select=id,data,updated_at&order=updated_at.desc",
        SUPABASE_URL
    );
    let res = client
        .get(&url)
        .header("apikey", SUPABASE_ANON_KEY)
        .header("Authorization", format!("Bearer {}", SUPABASE_ANON_KEY))
        .send()
        .await
        .map_err(|e| format!("Gagal memuat data roadmap: {e}"))?;
    let status = res.status();
    if !status.is_success() {
        return Err(format!("Gagal memuat data roadmap ({})", status.as_u16()));
    }
    let body = res
        .text()
        .await
        .map_err(|e| format!("Gagal membaca respons roadmap: {e}"))?;
    let value: Value = serde_json::from_str(&body)
        .map_err(|e| format!("Respons roadmap bukan JSON yang valid: {e}"))?;
    parse_project_rows(value)
}

pub async fn sync(
    client: &reqwest::Client,
    rows: &[(String, Project)],
    deletes: &[String],
) -> Result<(), String> {
    let payload = sync_payload(rows, deletes, WRITE_TOKEN);
    let body = serde_json::to_string(&payload)
        .map_err(|e| format!("Gagal menyusun data simpan: {e}"))?;
    let res = client
        .post(GAS_URL)
        .header("Content-Type", "text/plain;charset=utf-8")
        .body(body)
        .send()
        .await
        .map_err(|e| format!("Gagal menyimpan roadmap: {e}"))?;
    let status = res.status().as_u16();
    let text = res
        .text()
        .await
        .map_err(|e| format!("Gagal membaca respons simpan: {e}"))?;
    check_sync_response(status, &text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Project;
    use serde_json::json;

    #[test]
    fn parse_rows_takes_row_id_over_data_id() {
        let value = json!([
            {
                "id": "row-1",
                "updated_at": "2026-06-01T10:00:00Z",
                "data": {
                    "id": "data-id",
                    "name": "Proyek Satu",
                    "status": "On Track",
                    "customField": { "a": 1 }
                }
            }
        ]);

        let projects = parse_project_rows(value).expect("baris valid");
        assert_eq!(projects.len(), 1);
        assert_eq!(projects[0].id, "row-1");
        assert_eq!(projects[0].name, "Proyek Satu");
        assert_eq!(projects[0].status, "On Track");
        assert_eq!(projects[0].extra.get("customField"), Some(&json!({ "a": 1 })));
    }

    #[test]
    fn parse_rows_accepts_single_element_data_array() {
        let value = json!([
            {
                "id": "row-2",
                "data": [
                    {
                        "id": "inside",
                        "name": "Proyek Array",
                        "milestones": []
                    }
                ]
            }
        ]);

        let projects = parse_project_rows(value).expect("data array satu elemen");
        assert_eq!(projects.len(), 1);
        assert_eq!(projects[0].id, "row-2");
        assert_eq!(projects[0].name, "Proyek Array");
    }

    #[test]
    fn parse_rows_rejects_rows_without_valid_data() {
        for bad in [
            json!([{ "id": "x", "data": null }]),
            json!([{ "id": "x" }]),
            json!([{ "id": "x", "data": [] }]),
            json!([{ "id": "x", "data": "teks" }]),
            json!([{ "id": "x", "data": [null] }]),
            json!([{ "data": { "name": "tanpa id" } }]),
            json!(["bukan objek"]),
        ] {
            let err = parse_project_rows(bad).expect_err("harus error");
            assert!(
                err.to_lowercase().contains("proyek") || err.to_lowercase().contains("roadmap"),
                "pesan error harus jelas dalam bahasa Indonesia: {err}"
            );
        }

        let err = parse_project_rows(json!({ "bukan": "array" })).expect_err("bukan array");
        assert!(err.to_lowercase().contains("roadmap"), "pesan: {err}");
    }

    #[test]
    fn sync_payload_has_expected_shape() {
        let project = Project {
            id: "p1".into(),
            name: "Proyek Uji".into(),
            status: "On Track".into(),
            ..Default::default()
        };
        let rows = vec![("p1".to_string(), project)];
        let payload = sync_payload(&rows, &[], "x");

        assert_eq!(
            payload,
            json!({
                "action": "sync",
                "token": "x",
                "payload": {
                    "rows": [
                        {
                            "id": "p1",
                            "data": {
                                "id": "p1",
                                "name": "Proyek Uji",
                                "code": "",
                                "category": "",
                                "description": "",
                                "status": "On Track",
                                "priority": "",
                                "tags": [],
                                "startDate": "",
                                "targetReleaseDate": "",
                                "archived": false,
                                "milestones": []
                            }
                        }
                    ],
                    "deletes": []
                }
            })
        );
    }

    #[test]
    fn sync_payload_includes_deletes() {
        let payload = sync_payload(&[], &["a".to_string(), "b".to_string()], "tok");
        assert_eq!(payload["payload"]["rows"], json!([]));
        assert_eq!(payload["payload"]["deletes"], json!(["a", "b"]));
        assert_eq!(payload["token"], json!("tok"));
    }

    #[test]
    fn sync_response_handles_http_status_and_success_false() {
        assert!(check_sync_response(200, r#"{"success":true}"#).is_ok());
        assert!(check_sync_response(200, r#"{"ok":true}"#).is_ok());

        let err = check_sync_response(200, "bukan json").expect_err("2xx bukan JSON harus error");
        assert!(err.to_lowercase().contains("json"), "pesan: {err}");

        let err = check_sync_response(200, "<!DOCTYPE html><html><body>Login</body></html>")
            .expect_err("2xx HTML harus error");
        assert!(err.to_lowercase().contains("html"), "pesan: {err}");

        let err = check_sync_response(200, "  <html>ok</html>").expect_err("2xx HTML harus error");
        assert!(err.to_lowercase().contains("html"), "pesan: {err}");

        let err = check_sync_response(200, "").expect_err("2xx kosong harus error");
        assert!(err.to_lowercase().contains("json"), "pesan: {err}");

        let err = check_sync_response(500, "boom").expect_err("HTTP 500 harus error");
        assert!(err.contains("500"), "pesan: {err}");

        let err = check_sync_response(401, "").expect_err("HTTP 401 harus error");
        assert!(err.contains("401"), "pesan: {err}");

        let err = check_sync_response(200, r#"{"success":false,"error":"Token tidak valid"}"#)
            .expect_err("success:false harus error");
        assert!(err.contains("Token tidak valid"), "pesan: {err}");

        let err = check_sync_response(200, r#"{"success":false}"#)
            .expect_err("success:false tanpa pesan harus error");
        assert!(!err.is_empty());
    }

    #[test]
    fn http_client_is_built_with_timeout() {
        assert!(http_client().is_ok());
    }
}
