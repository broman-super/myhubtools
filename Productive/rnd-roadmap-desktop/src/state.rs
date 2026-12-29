use std::collections::BTreeSet;

use chrono::{DateTime, FixedOffset, Utc};

use crate::model::Project;
use crate::tree::effective_status;

/// Tanggal `YYYY-MM-DD` dalam zona Asia/Jakarta (WIB, UTC+7).
pub fn ymd_wib(utc: DateTime<Utc>) -> String {
    match FixedOffset::east_opt(7 * 3600) {
        Some(offset) => utc.with_timezone(&offset).format("%Y-%m-%d").to_string(),
        None => utc.format("%Y-%m-%d").to_string(),
    }
}

/// Hari ini (WIB) dalam format `YYYY-MM-DD`, tidak bergantung zona mesin.
pub fn today_wib() -> String {
    ymd_wib(Utc::now())
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SyncBatch {
    pub rows: Vec<(String, Project)>,
    pub deletes: Vec<String>,
}

#[derive(Debug, Default, Clone)]
pub struct SaveQueue {
    dirty: BTreeSet<String>,
    pending_deletes: Vec<String>,
}

impl SaveQueue {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn mark_dirty(&mut self, id: &str) {
        if !id.is_empty() {
            self.dirty.insert(id.to_string());
        }
    }

    pub fn take_batch(&mut self, projects: &[Project]) -> Option<SyncBatch> {
        let dirty = std::mem::take(&mut self.dirty);
        let deletes = std::mem::take(&mut self.pending_deletes);
        let mut rows = Vec::new();
        let mut missing = BTreeSet::new();
        for id in dirty {
            match projects.iter().find(|p| p.id == id) {
                Some(p) => rows.push((id, p.clone())),
                // Id belum ada di daftar (mis. view terfilter): simpan untuk batch berikutnya.
                None => {
                    missing.insert(id);
                }
            }
        }
        self.dirty = missing;
        if rows.is_empty() && deletes.is_empty() {
            return None;
        }
        Some(SyncBatch { rows, deletes })
    }

    pub fn requeue_failed(&mut self, batch: SyncBatch) {
        for (id, _) in batch.rows {
            if !id.is_empty() {
                self.dirty.insert(id);
            }
        }
        for id in batch.deletes {
            if !self.pending_deletes.contains(&id) {
                self.pending_deletes.push(id);
            }
        }
    }

    pub fn is_dirty(&self) -> bool {
        !self.dirty.is_empty() || !self.pending_deletes.is_empty()
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Summary {
    pub total: usize,
    pub active: usize,
    pub done: usize,
    pub at_risk: usize,
}

/// Ringkasan dashboard atas proyek aktif (non-arsip, non-sampah), meniru web.
pub fn dashboard_summary(projects: &[Project], today: &str) -> Summary {
    let mut summary = Summary::default();
    for p in projects
        .iter()
        .filter(|p| !p.is_trashed() && !p.is_archived())
    {
        summary.total += 1;
        match effective_status(p, today) {
            "Done" => summary.done += 1,
            "At Risk" => summary.at_risk += 1,
            _ => summary.active += 1,
        }
    }
    summary
}

pub fn filter_projects<'a>(
    projects: &'a [Project],
    query: &str,
    status: &str,
    show_archived: bool,
    today: &str,
) -> Vec<&'a Project> {
    let needle = query.trim().to_lowercase();
    projects
        .iter()
        .filter(|p| !p.is_trashed())
        .filter(|p| show_archived || !p.is_archived())
        .filter(|p| status.is_empty() || status == "all" || effective_status(p, today) == status)
        .filter(|p| {
            needle.is_empty()
                || p.name.to_lowercase().contains(&needle)
                || p.code.to_lowercase().contains(&needle)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Milestone;
    use serde_json::json;

    #[test]
    fn ymd_wib_date_changes_at_17_utc() {
        let before = DateTime::parse_from_rfc3339("2026-06-01T16:59:59Z")
            .expect("rfc3339")
            .with_timezone(&Utc);
        let after = DateTime::parse_from_rfc3339("2026-06-01T17:00:00Z")
            .expect("rfc3339")
            .with_timezone(&Utc);
        assert_eq!(ymd_wib(before), "2026-06-01");
        assert_eq!(ymd_wib(after), "2026-06-02");

        let today = today_wib();
        assert_eq!(today.len(), 10);
        assert!(chrono::NaiveDate::parse_from_str(&today, "%Y-%m-%d").is_ok());
    }

    fn project(id: &str, name: &str, code: &str, status: &str) -> Project {
        Project {
            id: id.into(),
            name: name.into(),
            code: code.into(),
            status: status.into(),
            ..Default::default()
        }
    }

    fn ids<'a>(projects: &'a [&'a Project]) -> Vec<&'a str> {
        projects.iter().map(|p| p.id.as_str()).collect()
    }

    #[test]
    fn take_batch_only_dirty_existing_and_keeps_redirty() {
        let mut projects = vec![
            project("A", "Proyek A", "PA", "On Track"),
            project("B", "Proyek B", "PB", "On Track"),
            project("C", "Proyek C", "PC", "On Track"),
        ];
        let mut queue = SaveQueue::new();
        assert!(!queue.is_dirty());

        queue.mark_dirty("A");
        queue.mark_dirty("B");
        assert!(queue.is_dirty());

        let batch = queue.take_batch(&projects).expect("batch A,B");
        let row_ids: Vec<&str> = batch.rows.iter().map(|(id, _)| id.as_str()).collect();
        assert_eq!(row_ids, vec!["A", "B"]);
        assert!(batch.deletes.is_empty());
        assert!(!queue.is_dirty());
        assert!(!row_ids.contains(&"C"));

        // A berubah lagi saat batch berjalan: harus tetap dirty setelah sukses.
        projects[0].name = "Proyek A Baru".into();
        queue.mark_dirty("A");
        assert!(queue.is_dirty());
        drop(batch); // batch sukses tidak memanggil apa pun

        assert!(queue.is_dirty());
        let next = queue.take_batch(&projects).expect("batch berikutnya A");
        let row_ids: Vec<&str> = next.rows.iter().map(|(id, _)| id.as_str()).collect();
        assert_eq!(row_ids, vec!["A"]);
        assert_eq!(next.rows[0].1.name, "Proyek A Baru");
        assert!(!queue.is_dirty());
        assert!(queue.take_batch(&projects).is_none());

        // id dirty yang tidak ada di daftar projects tidak dikirim, tetapi tetap dirty.
        queue.mark_dirty("tidak-ada");
        assert!(queue.is_dirty());
        assert!(queue.take_batch(&projects).is_none());
        assert!(queue.is_dirty());
    }

    #[test]
    fn take_batch_keeps_unknown_dirty_ids_until_project_present() {
        let mut projects = vec![project("A", "Proyek A", "PA", "On Track")];
        let mut queue = SaveQueue::new();
        queue.mark_dirty("A");
        queue.mark_dirty("baru");

        // "baru" belum ada di projects: hanya A yang terkirim, "baru" tetap dirty.
        let batch = queue.take_batch(&projects).expect("batch A");
        let row_ids: Vec<&str> = batch.rows.iter().map(|(id, _)| id.as_str()).collect();
        assert_eq!(row_ids, vec!["A"]);
        assert!(queue.is_dirty());
        assert!(queue.take_batch(&projects).is_none());
        assert!(queue.is_dirty());

        // Setelah proyek baru masuk daftar, take_batch berikutnya mengirimnya.
        projects.push(project("baru", "Proyek Baru", "PB", "On Track"));
        let next = queue.take_batch(&projects).expect("batch baru");
        let row_ids: Vec<&str> = next.rows.iter().map(|(id, _)| id.as_str()).collect();
        assert_eq!(row_ids, vec!["baru"]);
        assert_eq!(next.rows[0].1.name, "Proyek Baru");
        assert!(!queue.is_dirty());
        assert!(queue.take_batch(&projects).is_none());
    }

    #[test]
    fn requeue_failed_restores_rows_and_deletes_without_duplicates() {
        let projects = vec![
            project("A", "Proyek A", "PA", "On Track"),
            project("B", "Proyek B", "PB", "On Track"),
        ];
        let mut queue = SaveQueue::new();

        let failed = SyncBatch {
            rows: vec![
                ("A".into(), projects[0].clone()),
                ("B".into(), projects[1].clone()),
                ("A".into(), projects[0].clone()),
            ],
            deletes: vec!["d1".into(), "d2".into(), "d1".into()],
        };
        queue.mark_dirty("B"); // perubahan baru selama batch gagal
        queue.requeue_failed(failed);
        queue.requeue_failed(SyncBatch {
            rows: vec![("A".into(), projects[0].clone())],
            deletes: vec!["d1".into()],
        });
        assert!(queue.is_dirty());

        let batch = queue.take_batch(&projects).expect("batch ulang");
        let row_ids: Vec<&str> = batch.rows.iter().map(|(id, _)| id.as_str()).collect();
        assert_eq!(row_ids, vec!["A", "B"]);
        assert_eq!(batch.deletes, vec!["d1", "d2"]);
        assert!(!queue.is_dirty());
        assert!(queue.take_batch(&projects).is_none());
    }

    #[test]
    fn dashboard_summary_uses_effective_status_and_hides_trashed() {
        let mut done = project("p1", "Selesai", "S1", "On Track");
        done.extra.insert("autoStatus".into(), json!(true));
        done.milestones = vec![Milestone {
            id: "m1".into(),
            status: "Selesai".into(),
            ..Default::default()
        }];

        let mut at_risk = project("p2", "Berisiko", "S2", "On Track");
        at_risk.extra.insert("autoStatus".into(), json!(true));
        at_risk.milestones = vec![Milestone {
            id: "m2".into(),
            status: "Berjalan".into(),
            target_date: "2026-05-01".into(),
            ..Default::default()
        }];

        let mut archived = project("p3", "Arsip", "S3", "Done");
        archived.archived = true;

        let mut trashed = project("p4", "Sampah", "S4", "Done");
        trashed.trashed_at = Some("2026-06-01T00:00:00Z".into());

        let projects = vec![
            done,
            at_risk,
            project("p5", "Berjalan", "S5", "On Track"),
            project("p6", "Ide", "S6", "Ideation"),
            archived,
            trashed,
        ];

        assert_eq!(
            dashboard_summary(&projects, "2026-06-01"),
            Summary {
                total: 4,
                active: 2,
                done: 1,
                at_risk: 1,
            }
        );
        assert_eq!(dashboard_summary(&[], "2026-06-01"), Summary::default());
    }

    #[test]
    fn filter_projects_hides_trashed_and_respects_archived_status_query() {
        let mut done = project("p1", "Proyek Alpha", "ALP-1", "On Track");
        done.extra.insert("autoStatus".into(), json!(true));
        done.milestones = vec![Milestone {
            id: "m1".into(),
            status: "Selesai".into(),
            ..Default::default()
        }];

        let mut at_risk = project("p2", "Proyek Beta", "BET-2", "On Track");
        at_risk.extra.insert("autoStatus".into(), json!(true));
        at_risk.milestones = vec![Milestone {
            id: "m2".into(),
            status: "Berjalan".into(),
            target_date: "2026-05-01".into(),
            ..Default::default()
        }];

        let mut archived = project("p3", "Proyek Gamma", "GAM-3", "On Track");
        archived.archived = true;

        let mut trashed = project("p4", "Proyek Alpha Sampah", "ALP-4", "Done");
        trashed.trashed_at = Some("2026-06-01T00:00:00Z".into());

        let projects = vec![
            done,
            at_risk,
            archived,
            trashed,
            project("p5", "Proyek Delta", "DEL-5", "On Track"),
        ];
        let today = "2026-06-01";

        // Default: tanpa arsip dan tanpa sampah.
        assert_eq!(ids(&filter_projects(&projects, "", "all", false, today)), vec!["p1", "p2", "p5"]);
        assert_eq!(ids(&filter_projects(&projects, "", "", false, today)), vec!["p1", "p2", "p5"]);

        // Toggle arsip menampilkan arsip, sampah tetap tersembunyi.
        assert_eq!(
            ids(&filter_projects(&projects, "", "all", true, today)),
            vec!["p1", "p2", "p3", "p5"]
        );

        // Filter status memakai effective_status (autoStatus).
        assert_eq!(ids(&filter_projects(&projects, "", "Done", false, today)), vec!["p1"]);
        assert_eq!(ids(&filter_projects(&projects, "", "At Risk", false, today)), vec!["p2"]);
        assert_eq!(
            ids(&filter_projects(&projects, "", "On Track", false, today)),
            vec!["p5"]
        );
        assert!(filter_projects(&projects, "", "Done", true, today)
            .iter()
            .all(|p| p.id != "p4"));

        // Pencarian case-insensitive pada nama dan kode, trim spasi.
        assert_eq!(ids(&filter_projects(&projects, "ALPHA", "all", false, today)), vec!["p1"]);
        assert_eq!(ids(&filter_projects(&projects, "  bet-2 ", "all", false, today)), vec!["p2"]);
        assert!(filter_projects(&projects, "alpha", "all", false, today)
            .iter()
            .all(|p| p.id != "p4"));
        assert!(filter_projects(&projects, "gamma", "all", false, today).is_empty());
        assert_eq!(
            ids(&filter_projects(&projects, "gamma", "all", true, today)),
            vec!["p3"]
        );
        assert!(filter_projects(&projects, "tidak ada", "all", true, today).is_empty());
    }
}
