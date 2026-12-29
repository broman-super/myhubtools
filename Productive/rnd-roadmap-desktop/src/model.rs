use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};

/// Map JSON `null` to `T::default()` instead of failing deserialization.
fn null_to_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de> + Default,
{
    Ok(Option::<T>::deserialize(deserializer)?.unwrap_or_default())
}

/// Accept bool, `null`, or `"true"`/`"false"` strings for boolean fields.
fn boolish<'de, D>(deserializer: D) -> Result<bool, D::Error>
where
    D: Deserializer<'de>,
{
    match Value::deserialize(deserializer)? {
        Value::Bool(b) => Ok(b),
        Value::String(s) => Ok(matches!(
            s.trim().to_ascii_lowercase().as_str(),
            "true" | "1" | "yes"
        )),
        _ => Ok(false),
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Project {
    #[serde(default, deserialize_with = "null_to_default")]
    pub id: String,
    #[serde(default, deserialize_with = "null_to_default")]
    pub name: String,
    #[serde(default, deserialize_with = "null_to_default")]
    pub code: String,
    #[serde(default, deserialize_with = "null_to_default")]
    pub category: String,
    #[serde(default, deserialize_with = "null_to_default")]
    pub description: String,
    #[serde(default, deserialize_with = "null_to_default")]
    pub status: String,
    #[serde(default, deserialize_with = "null_to_default")]
    pub priority: String,
    #[serde(default, deserialize_with = "null_to_default")]
    pub tags: Vec<String>,
    #[serde(default, deserialize_with = "null_to_default")]
    pub start_date: String,
    #[serde(default, deserialize_with = "null_to_default")]
    pub target_release_date: String,
    #[serde(default, deserialize_with = "boolish")]
    pub archived: bool,
    #[serde(
        default,
        deserialize_with = "null_to_default",
        skip_serializing_if = "Option::is_none"
    )]
    pub trashed_at: Option<String>,
    #[serde(default, deserialize_with = "null_to_default")]
    pub milestones: Vec<Milestone>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Project {
    pub fn is_trashed(&self) -> bool {
        self.trashed_at
            .as_deref()
            .is_some_and(|v| !v.trim().is_empty())
    }

    pub fn is_archived(&self) -> bool {
        self.archived
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Milestone {
    #[serde(default, deserialize_with = "null_to_default")]
    pub id: String,
    #[serde(default, deserialize_with = "null_to_default")]
    pub title: String,
    #[serde(default, deserialize_with = "null_to_default")]
    pub description: String,
    #[serde(default, deserialize_with = "null_to_default")]
    pub status: String,
    #[serde(default, deserialize_with = "null_to_default")]
    pub target_date: String,
    #[serde(default, deserialize_with = "null_to_default")]
    pub completed_at: Option<String>,
    #[serde(default, deserialize_with = "null_to_default")]
    pub checklist: Vec<ChecklistItem>,
    #[serde(default, deserialize_with = "null_to_default")]
    pub children: Vec<Milestone>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ChecklistItem {
    #[serde(default, deserialize_with = "null_to_default")]
    pub id: String,
    #[serde(default, deserialize_with = "null_to_default")]
    pub title: String,
    #[serde(default, deserialize_with = "null_to_default")]
    pub notes: String,
    #[serde(default, deserialize_with = "boolish")]
    pub is_completed: bool,
    #[serde(default, deserialize_with = "null_to_default")]
    pub completed_at: Option<String>,
    #[serde(default, deserialize_with = "null_to_default")]
    pub photo_url: String,
    #[serde(default, deserialize_with = "boolish")]
    pub has_photo: bool,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// ID unik bergaya web (`id-<millis>-<n>`), tanpa dependency tambahan.
pub fn new_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let millis = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("id-{millis}-{n}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    #[test]
    fn tolerates_legacy_json_and_keeps_unknown_fields() {
        let raw = json!({
            "id": "p1",
            "name": "Proyek Uji",
            "code": "PU-001",
            "category": "IoT",
            "description": null,
            "status": "On Track",
            "priority": "P1",
            "tags": null,
            "startDate": "2026-03-01",
            "targetReleaseDate": "2026-11-15",
            "archived": "false",
            "trashedAt": "2026-06-01T10:00:00.000Z",
            "milestones": [
                {
                    "id": "m1",
                    "title": "Riset",
                    "description": null,
                    "status": "Selesai",
                    "targetDate": "2026-03-20",
                    "completedAt": "2026-03-18",
                    "checklist": [
                        {
                            "id": "c1",
                            "title": "Survey",
                            "notes": null,
                            "isCompleted": "true",
                            "completedAt": "2026-03-10",
                            "photoUrl": "https://x/foto.jpg",
                            "hasPhoto": "false",
                            "customFlag": 7
                        }
                    ],
                    "evaluations": [{ "id": "e1", "score": 4, "decision": "Go" }],
                    "children": null
                }
            ],
            "evaluations": [1, 2],
            "photoUrl": "https://x/proyek.jpg",
            "history": [{ "at": "2026-01-01", "by": "web" }]
        });

        let p: Project = serde_json::from_value(raw).expect("deserialize");
        assert_eq!(p.id, "p1");
        assert_eq!(p.description, "");
        assert!(p.tags.is_empty());
        assert!(!p.archived);
        assert!(!p.is_archived());
        assert!(p.is_trashed());
        assert_eq!(p.trashed_at.as_deref(), Some("2026-06-01T10:00:00.000Z"));

        let m = &p.milestones[0];
        assert!(m.children.is_empty());
        assert_eq!(m.description, "");
        assert_eq!(m.completed_at.as_deref(), Some("2026-03-18"));
        assert_eq!(
            m.extra.get("evaluations"),
            Some(&json!([{ "id": "e1", "score": 4, "decision": "Go" }]))
        );

        let c = &m.checklist[0];
        assert!(c.is_completed);
        assert!(!c.has_photo);
        assert_eq!(c.notes, "");
        assert_eq!(c.photo_url, "https://x/foto.jpg");
        assert_eq!(c.extra.get("customFlag"), Some(&json!(7)));

        let back: Value = serde_json::to_value(&p).expect("serialize");
        assert_eq!(back["archived"], json!(false));
        assert_eq!(back["tags"], json!([]));
        assert_eq!(back["trashedAt"], json!("2026-06-01T10:00:00.000Z"));
        assert_eq!(back["evaluations"], json!([1, 2]));
        assert_eq!(back["photoUrl"], json!("https://x/proyek.jpg"));
        assert_eq!(back["history"], json!([{ "at": "2026-01-01", "by": "web" }]));
        assert_eq!(back["milestones"][0]["children"], json!([]));
        assert_eq!(back["milestones"][0]["completedAt"], json!("2026-03-18"));
        assert_eq!(
            back["milestones"][0]["evaluations"],
            json!([{ "id": "e1", "score": 4, "decision": "Go" }])
        );
        assert_eq!(
            back["milestones"][0]["checklist"][0]["photoUrl"],
            json!("https://x/foto.jpg")
        );
        assert_eq!(back["milestones"][0]["checklist"][0]["isCompleted"], json!(true));
        assert_eq!(back["milestones"][0]["checklist"][0]["hasPhoto"], json!(false));
        assert_eq!(back["milestones"][0]["checklist"][0]["customFlag"], json!(7));
    }

    #[test]
    fn archived_string_true_and_active_defaults() {
        let p: Project = serde_json::from_value(json!({ "id": "p2", "name": "Kedua", "archived": "true" }))
            .expect("deserialize");
        assert!(p.archived);
        assert!(p.is_archived());
        assert!(!p.is_trashed());
        assert!(p.milestones.is_empty());
        assert!(p.tags.is_empty());

        let active: Project = serde_json::from_value(json!({ "archived": false })).expect("deserialize");
        assert!(!active.is_archived());
        assert!(active.id.is_empty());

        let empty: Project = serde_json::from_value(json!({})).expect("deserialize empty object");
        assert!(!empty.is_archived());
        assert!(!empty.is_trashed());

        let c: ChecklistItem = serde_json::from_value(json!({})).expect("deserialize checklist");
        assert!(!c.is_completed);
        assert!(!c.has_photo);

        let m: Milestone =
            serde_json::from_value(json!({ "checklist": null, "children": null })).expect("deserialize milestone");
        assert!(m.checklist.is_empty());
        assert!(m.children.is_empty());
    }

    #[test]
    fn new_id_is_unique_and_prefixed() {
        let a = new_id();
        let b = new_id();
        assert!(a.starts_with("id-"));
        assert!(b.starts_with("id-"));
        assert_ne!(a, b);
    }
}
