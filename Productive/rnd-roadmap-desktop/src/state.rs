use std::collections::BTreeSet;

use chrono::{DateTime, FixedOffset, Utc};

use crate::model::{new_id, ChecklistItem, Milestone, Project};
use crate::tree::{
    effective_status, find_milestone_mut, remove_milestone, soft_delete, toggle_checklist,
};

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

    /// Bersihkan seluruh antrean (dipakai saat pengguna memilih "Buang Perubahan").
    pub fn discard_all(&mut self) {
        self.dirty.clear();
        self.pending_deletes.clear();
    }

    /// Apakah ada perubahan yang benar-benar bisa dikirim (id ada di daftar proyek) atau hapus tertunda.
    pub fn has_sendable(&self, projects: &[Project]) -> bool {
        !self.pending_deletes.is_empty()
            || self
                .dirty
                .iter()
                .any(|id| projects.iter().any(|p| p.id == *id))
    }
}

pub const SAVE_DEBOUNCE_MS: u64 = 400;
pub const SAVE_RETRY_DELAY_MS: u64 = 2500;
pub const SAVED_VISIBLE_MS: u64 = 3000;
pub const MAX_SAVE_RETRIES: u32 = 3;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum SaveStatus {
    #[default]
    Idle,
    Saving,
    Saved,
    Error(String),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AutoSaveState {
    status: SaveStatus,
    failures: u32,
}

impl AutoSaveState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn status(&self) -> &SaveStatus {
        &self.status
    }

    pub fn failures(&self) -> u32 {
        self.failures
    }

    /// Mulai percobaan simpan (awal atau percobaan ulang otomatis).
    pub fn begin_save(&mut self) {
        self.status = SaveStatus::Saving;
    }

    pub fn mark_saved(&mut self) {
        self.status = SaveStatus::Saved;
        self.failures = 0;
    }

    /// Catat kegagalan; `true` bila masih boleh mencoba ulang otomatis (maks 3×).
    pub fn record_failure(&mut self, message: String) -> bool {
        self.status = SaveStatus::Error(message);
        self.failures = self.failures.saturating_add(1);
        self.failures <= MAX_SAVE_RETRIES
    }

    /// Catat kegagalan yang tidak dijadwalkan retry otomatis (jatah retry habis).
    pub fn record_fatal_failure(&mut self, message: String) {
        self.failures = MAX_SAVE_RETRIES + 1;
        self.status = SaveStatus::Error(message);
    }

    pub fn is_retrying(&self) -> bool {
        matches!(self.status, SaveStatus::Error(_)) && self.failures <= MAX_SAVE_RETRIES
    }

    pub fn is_failed(&self) -> bool {
        matches!(self.status, SaveStatus::Error(_)) && self.failures > MAX_SAVE_RETRIES
    }

    /// Tekan "Coba lagi": reset jatah retry dan tandai sedang menyimpan.
    pub fn request_retry(&mut self) {
        self.failures = 0;
        self.status = SaveStatus::Saving;
    }

    /// Tidak ada batch yang bisa dikirim: jangan biarkan status menggantung di Saving.
    pub fn stop_saving(&mut self) {
        if matches!(self.status, SaveStatus::Saving) {
            self.status = SaveStatus::Idle;
        }
    }

    /// "Tersimpan" hilang setelah beberapa detik; hanya bersihkan bila masih Saved.
    pub fn clear_saved(&mut self) {
        if matches!(self.status, SaveStatus::Saved) {
            self.status = SaveStatus::Idle;
        }
    }

    /// Buang eksplisit: batalkan status error/saving tanpa menyimpan.
    pub fn discard(&mut self) {
        self.failures = 0;
        self.status = SaveStatus::Idle;
    }

    /// Ada perubahan belum tersimpan (debounce, sedang simpan, atau gagal).
    pub fn has_unsaved(&self, queue: &SaveQueue) -> bool {
        queue.is_dirty() || matches!(self.status, SaveStatus::Saving | SaveStatus::Error(_))
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum CloseGuard {
    #[default]
    Idle,
    Confirm,
    Saving,
    Failed(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseDecision {
    CloseNow,
    Confirm,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseChoice {
    SaveAndExit,
    DiscardChanges,
    Cancel,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CloseOutcome {
    Stay,
    StartSave,
    CloseNow,
    DiscardAndClose,
    SaveFailed(String),
}

impl CloseGuard {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_active(&self) -> bool {
        !matches!(self, CloseGuard::Idle)
    }

    /// Keputusan saat jendela diminta tutup. Saat ada perubahan belum tersimpan, minta konfirmasi.
    pub fn request_close(&mut self, has_unsaved: bool) -> CloseDecision {
        if !has_unsaved {
            *self = CloseGuard::Idle;
            return CloseDecision::CloseNow;
        }
        if matches!(self, CloseGuard::Idle) {
            *self = CloseGuard::Confirm;
        }
        CloseDecision::Confirm
    }

    /// Pilihan di dialog konfirmasi.
    pub fn choose(&mut self, choice: CloseChoice) -> CloseOutcome {
        match choice {
            CloseChoice::Cancel => {
                *self = CloseGuard::Idle;
                CloseOutcome::Stay
            }
            CloseChoice::DiscardChanges => {
                *self = CloseGuard::Idle;
                CloseOutcome::DiscardAndClose
            }
            CloseChoice::SaveAndExit => {
                *self = CloseGuard::Saving;
                CloseOutcome::StartSave
            }
        }
    }

    /// Hasil sync yang dipicu "Simpan & Keluar".
    pub fn finish_save(&mut self, result: Result<(), String>) -> CloseOutcome {
        if !matches!(self, CloseGuard::Saving) {
            return CloseOutcome::Stay;
        }
        match result {
            Ok(()) => {
                *self = CloseGuard::Idle;
                CloseOutcome::CloseNow
            }
            Err(message) => {
                *self = CloseGuard::Failed(message.clone());
                CloseOutcome::SaveFailed(message)
            }
        }
    }

    /// Batalkan niat keluar saat simpan masih berjalan; jendela tetap terbuka.
    pub fn cancel_saving(&mut self) -> CloseOutcome {
        *self = CloseGuard::Idle;
        CloseOutcome::Stay
    }

    pub fn stay_after_failure(&mut self) -> CloseOutcome {
        *self = CloseGuard::Idle;
        CloseOutcome::Stay
    }

    pub fn discard_after_failure(&mut self) -> CloseOutcome {
        *self = CloseGuard::Idle;
        CloseOutcome::DiscardAndClose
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

fn find_project_mut<'a>(projects: &'a mut [Project], id: &str) -> Option<&'a mut Project> {
    projects.iter_mut().find(|p| p.id == id)
}

fn prepare_new_milestone(mut milestone: Milestone, today: &str) -> Milestone {
    if milestone.id.trim().is_empty() {
        milestone.id = new_id();
    }
    if milestone.status.trim().is_empty() {
        milestone.status = "Belum mulai".to_string();
    }
    milestone.completed_at = (milestone.status == "Selesai").then(|| today.to_string());
    milestone
}

pub fn project_add(projects: &mut Vec<Project>, queue: &mut SaveQueue, mut project: Project) -> String {
    if project.id.trim().is_empty() {
        project.id = new_id();
    }
    if project.status.trim().is_empty() {
        project.status = "Ideation".to_string();
    }
    let id = project.id.clone();
    projects.push(project);
    queue.mark_dirty(&id);
    id
}

/// Perbarui field yang dapat diedit; `milestones`, `trashedAt`, dan field asing tetap utuh.
pub fn project_update_fields(
    projects: &mut [Project],
    queue: &mut SaveQueue,
    id: &str,
    fields: Project,
) -> bool {
    let Some(p) = find_project_mut(projects, id) else {
        return false;
    };
    p.name = fields.name;
    p.code = fields.code;
    p.category = fields.category;
    p.description = fields.description;
    p.status = fields.status;
    p.priority = fields.priority;
    p.tags = fields.tags;
    p.start_date = fields.start_date;
    p.target_release_date = fields.target_release_date;
    p.archived = fields.archived;
    queue.mark_dirty(&p.id);
    true
}

pub fn project_soft_delete(
    projects: &mut [Project],
    queue: &mut SaveQueue,
    id: &str,
    now_iso: &str,
) -> bool {
    let Some(p) = find_project_mut(projects, id) else {
        return false;
    };
    soft_delete(p, now_iso);
    queue.mark_dirty(&p.id);
    true
}

pub fn milestone_add(
    projects: &mut [Project],
    queue: &mut SaveQueue,
    project_id: &str,
    milestone: Milestone,
    today: &str,
) -> Option<String> {
    let p = find_project_mut(projects, project_id)?;
    let milestone = prepare_new_milestone(milestone, today);
    let id = milestone.id.clone();
    p.milestones.push(milestone);
    queue.mark_dirty(project_id);
    Some(id)
}

pub fn milestone_add_child(
    projects: &mut [Project],
    queue: &mut SaveQueue,
    project_id: &str,
    parent_id: &str,
    milestone: Milestone,
    today: &str,
) -> Option<String> {
    let p = find_project_mut(projects, project_id)?;
    let parent = find_milestone_mut(&mut p.milestones, parent_id)?;
    let milestone = prepare_new_milestone(milestone, today);
    let id = milestone.id.clone();
    parent.children.push(milestone);
    queue.mark_dirty(project_id);
    Some(id)
}

pub fn milestone_update(
    projects: &mut [Project],
    queue: &mut SaveQueue,
    project_id: &str,
    milestone_id: &str,
    fields: Milestone,
    today: &str,
) -> bool {
    let Some(p) = find_project_mut(projects, project_id) else {
        return false;
    };
    let Some(m) = find_milestone_mut(&mut p.milestones, milestone_id) else {
        return false;
    };
    let was_done = m.status == "Selesai";
    m.title = fields.title;
    m.description = fields.description;
    m.status = fields.status;
    m.target_date = fields.target_date;
    if m.status == "Selesai" {
        let has_completed = m
            .completed_at
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty());
        if !was_done || !has_completed {
            m.completed_at = Some(today.to_string());
        }
    } else {
        m.completed_at = None;
    }
    queue.mark_dirty(project_id);
    true
}

pub fn milestone_delete(
    projects: &mut [Project],
    queue: &mut SaveQueue,
    project_id: &str,
    milestone_id: &str,
) -> bool {
    let Some(p) = find_project_mut(projects, project_id) else {
        return false;
    };
    if remove_milestone(&mut p.milestones, milestone_id) {
        queue.mark_dirty(project_id);
        true
    } else {
        false
    }
}

pub fn checklist_add(
    projects: &mut [Project],
    queue: &mut SaveQueue,
    project_id: &str,
    milestone_id: &str,
    mut item: ChecklistItem,
    today: &str,
) -> Option<String> {
    let p = find_project_mut(projects, project_id)?;
    let milestone = find_milestone_mut(&mut p.milestones, milestone_id)?;
    if item.id.trim().is_empty() {
        item.id = new_id();
    }
    item.completed_at = item.is_completed.then(|| today.to_string());
    let id = item.id.clone();
    milestone.checklist.push(item);
    queue.mark_dirty(project_id);
    Some(id)
}

pub fn checklist_toggle(
    projects: &mut [Project],
    queue: &mut SaveQueue,
    project_id: &str,
    milestone_id: &str,
    item_id: &str,
    today: &str,
) -> bool {
    let Some(p) = find_project_mut(projects, project_id) else {
        return false;
    };
    let Some(m) = find_milestone_mut(&mut p.milestones, milestone_id) else {
        return false;
    };
    if toggle_checklist(m, item_id, today) {
        queue.mark_dirty(project_id);
        true
    } else {
        false
    }
}

pub fn checklist_update(
    projects: &mut [Project],
    queue: &mut SaveQueue,
    project_id: &str,
    milestone_id: &str,
    item_id: &str,
    fields: ChecklistItem,
    today: &str,
) -> bool {
    let Some(p) = find_project_mut(projects, project_id) else {
        return false;
    };
    let Some(m) = find_milestone_mut(&mut p.milestones, milestone_id) else {
        return false;
    };
    let Some(item) = m.checklist.iter_mut().find(|c| c.id == item_id) else {
        return false;
    };
    let was_done = item.is_completed;
    item.title = fields.title;
    item.notes = fields.notes;
    item.is_completed = fields.is_completed;
    if item.is_completed {
        let has_completed = item
            .completed_at
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty());
        if !was_done || !has_completed {
            item.completed_at = Some(today.to_string());
        }
    } else {
        item.completed_at = None;
    }
    queue.mark_dirty(project_id);
    true
}

pub fn checklist_delete(
    projects: &mut [Project],
    queue: &mut SaveQueue,
    project_id: &str,
    milestone_id: &str,
    item_id: &str,
) -> bool {
    let Some(p) = find_project_mut(projects, project_id) else {
        return false;
    };
    let Some(m) = find_milestone_mut(&mut p.milestones, milestone_id) else {
        return false;
    };
    let before = m.checklist.len();
    m.checklist.retain(|c| c.id != item_id);
    if m.checklist.len() != before {
        queue.mark_dirty(project_id);
        true
    } else {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ChecklistItem, Milestone};
    use crate::tree::flatten;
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

    fn find_ms<'a>(projects: &'a [Project], pid: &str, mid: &str) -> &'a Milestone {
        let p = projects.iter().find(|p| p.id == pid).expect("proyek");
        flatten(&p.milestones)
            .into_iter()
            .find(|(_, m)| m.id == mid)
            .map(|(_, m)| m)
            .expect("milestone")
    }

    #[test]
    fn project_add_fills_defaults_and_marks_dirty() {
        let mut projects = Vec::new();
        let mut queue = SaveQueue::new();

        let id = project_add(&mut projects, &mut queue, Project::default());
        assert!(id.starts_with("id-"));
        assert_eq!(projects.len(), 1);
        let p = &projects[0];
        assert_eq!(p.id, id);
        assert_eq!(p.status, "Ideation");
        assert!(!p.archived);
        assert!(p.milestones.is_empty());
        assert!(queue.is_dirty());

        let batch = queue.take_batch(&projects).expect("batch baru");
        assert_eq!(batch.rows.len(), 1);
        assert_eq!(batch.rows[0].0, id);

        let explicit = Project {
            id: "p2".into(),
            name: "Proyek Dua".into(),
            status: "On Track".into(),
            ..Default::default()
        };
        let id2 = project_add(&mut projects, &mut queue, explicit);
        assert_eq!(id2, "p2");
        assert_eq!(projects[1].status, "On Track");
    }

    #[test]
    fn project_update_fields_preserves_unknown_fields_and_marks_dirty() {
        let mut extra = serde_json::Map::new();
        extra.insert("evaluations".into(), json!([{ "id": "e1", "score": 5 }]));
        extra.insert("history".into(), json!([{ "at": "2026-01-01", "by": "web" }]));
        let mut projects = vec![Project {
            id: "p1".into(),
            name: "Lama".into(),
            status: "Ideation".into(),
            milestones: vec![Milestone {
                id: "m1".into(),
                title: "Riset".into(),
                ..Default::default()
            }],
            extra,
            ..Default::default()
        }];
        let mut queue = SaveQueue::new();

        let fields = Project {
            name: "Baru".into(),
            code: "KD-1".into(),
            category: "IoT".into(),
            description: "Deskripsi baru".into(),
            status: "On Track".into(),
            priority: "P1".into(),
            tags: vec!["sensor".into(), "iot".into()],
            start_date: "2026-01-01".into(),
            target_release_date: "2026-06-01".into(),
            archived: true,
            ..Default::default()
        };
        assert!(project_update_fields(&mut projects, &mut queue, "p1", fields));
        let p = &projects[0];
        assert_eq!(p.id, "p1");
        assert_eq!(p.name, "Baru");
        assert_eq!(p.code, "KD-1");
        assert_eq!(p.category, "IoT");
        assert_eq!(p.description, "Deskripsi baru");
        assert_eq!(p.status, "On Track");
        assert_eq!(p.priority, "P1");
        assert_eq!(p.tags, vec!["sensor".to_string(), "iot".to_string()]);
        assert_eq!(p.start_date, "2026-01-01");
        assert_eq!(p.target_release_date, "2026-06-01");
        assert!(p.archived);
        assert_eq!(p.milestones.len(), 1);
        assert_eq!(p.extra.get("evaluations"), Some(&json!([{ "id": "e1", "score": 5 }])));
        assert_eq!(
            p.extra.get("history"),
            Some(&json!([{ "at": "2026-01-01", "by": "web" }]))
        );
        assert!(queue.is_dirty());

        let mut queue2 = SaveQueue::new();
        let mut projects2 = vec![project("p1", "A", "A1", "On Track")];
        assert!(!project_update_fields(
            &mut projects2,
            &mut queue2,
            "tidak-ada",
            Project::default()
        ));
        assert!(!queue2.is_dirty());
    }

    #[test]
    fn project_soft_delete_marks_dirty_and_hides_project() {
        let mut projects = vec![
            project("p1", "Proyek Satu", "P1", "On Track"),
            project("p2", "Proyek Dua", "P2", "On Track"),
        ];
        let mut queue = SaveQueue::new();

        assert!(project_soft_delete(
            &mut projects,
            &mut queue,
            "p1",
            "2026-06-01T03:15:00.000Z"
        ));
        assert_eq!(
            projects[0].trashed_at.as_deref(),
            Some("2026-06-01T03:15:00.000Z")
        );
        assert!(projects[0].is_trashed());
        assert!(queue.is_dirty());
        assert_eq!(dashboard_summary(&projects, "2026-06-01").total, 1);
        assert!(filter_projects(&projects, "", "all", true, "2026-06-01")
            .iter()
            .all(|p| p.id != "p1"));

        let mut queue2 = SaveQueue::new();
        assert!(!project_soft_delete(&mut projects, &mut queue2, "tidak-ada", "x"));
        assert!(!queue2.is_dirty());
    }

    #[test]
    fn milestone_add_child_update_delete_and_completion() {
        let mut projects = vec![project("p1", "Proyek", "P1", "On Track")];
        let mut queue = SaveQueue::new();

        let mut extra = serde_json::Map::new();
        extra.insert("evaluations".into(), json!([{ "id": "e1", "score": 4 }]));
        let ms = Milestone {
            title: "Riset".into(),
            status: "Berjalan".into(),
            target_date: "2026-07-01".into(),
            extra,
            ..Default::default()
        };
        let mid = milestone_add(&mut projects, &mut queue, "p1", ms, "2026-06-01").expect("tambah");
        assert!(mid.starts_with("id-"));
        assert!(queue.is_dirty());

        let child = milestone_add_child(
            &mut projects,
            &mut queue,
            "p1",
            &mid,
            Milestone {
                title: "Sub Riset".into(),
                ..Default::default()
            },
            "2026-06-01",
        )
        .expect("tambah sub");
        assert!(child.starts_with("id-"));
        assert_ne!(child, mid);
        {
            let sub = find_ms(&projects, "p1", &child);
            assert_eq!(sub.status, "Belum mulai");
            assert_eq!(sub.completed_at, None);
        }

        queue.take_batch(&projects);
        let fields = Milestone {
            title: "Riset v2".into(),
            description: "Deskripsi".into(),
            status: "Selesai".into(),
            target_date: "2026-07-02".into(),
            ..Default::default()
        };
        assert!(milestone_update(
            &mut projects,
            &mut queue,
            "p1",
            &mid,
            fields,
            "2026-06-15"
        ));
        assert!(queue.is_dirty());
        {
            let root = find_ms(&projects, "p1", &mid);
            assert_eq!(root.title, "Riset v2");
            assert_eq!(root.description, "Deskripsi");
            assert_eq!(root.status, "Selesai");
            assert_eq!(root.target_date, "2026-07-02");
            assert_eq!(root.completed_at.as_deref(), Some("2026-06-15"));
            assert_eq!(root.children.len(), 1);
            assert_eq!(root.children[0].id, child);
            assert_eq!(root.extra.get("evaluations"), Some(&json!([{ "id": "e1", "score": 4 }])));
        }

        // Edit judul saat tetap Selesai tidak menimpa completedAt.
        let keep = Milestone {
            title: "Riset v3".into(),
            status: "Selesai".into(),
            ..Default::default()
        };
        assert!(milestone_update(
            &mut projects,
            &mut queue,
            "p1",
            &mid,
            keep,
            "2026-06-20"
        ));
        assert_eq!(
            find_ms(&projects, "p1", &mid).completed_at.as_deref(),
            Some("2026-06-15")
        );

        // Ubah dari Selesai mengosongkan completedAt.
        let reopen = Milestone {
            title: "Riset v3".into(),
            status: "Berjalan".into(),
            ..Default::default()
        };
        assert!(milestone_update(
            &mut projects,
            &mut queue,
            "p1",
            &mid,
            reopen,
            "2026-06-20"
        ));
        assert_eq!(find_ms(&projects, "p1", &mid).completed_at, None);

        queue.take_batch(&projects);
        assert!(milestone_delete(&mut projects, &mut queue, "p1", &child));
        assert!(queue.is_dirty());
        assert!(find_ms(&projects, "p1", &mid).children.is_empty());

        queue.take_batch(&projects);
        assert!(!milestone_add(
            &mut projects,
            &mut queue,
            "tidak-ada",
            Milestone {
                title: "X".into(),
                ..Default::default()
            },
            "2026-06-01"
        )
        .is_some());
        assert!(milestone_add_child(
            &mut projects,
            &mut queue,
            "p1",
            "tidak-ada",
            Milestone {
                title: "X".into(),
                ..Default::default()
            },
            "2026-06-01"
        )
        .is_none());
        assert!(!milestone_update(
            &mut projects,
            &mut queue,
            "p1",
            "tidak-ada",
            Milestone::default(),
            "2026-06-01"
        ));
        assert!(!milestone_delete(&mut projects, &mut queue, "p1", "tidak-ada"));
        assert!(!milestone_delete(&mut projects, &mut queue, "tidak-ada", &mid));
        assert!(!queue.is_dirty());
    }

    #[test]
    fn checklist_add_toggle_update_delete() {
        let mut projects = vec![project("p1", "Proyek", "P1", "On Track")];
        let mut queue = SaveQueue::new();
        let mid = milestone_add(
            &mut projects,
            &mut queue,
            "p1",
            Milestone {
                title: "Riset".into(),
                ..Default::default()
            },
            "2026-06-01",
        )
        .expect("milestone");

        let mut extra = serde_json::Map::new();
        extra.insert("customFlag".into(), json!(7));
        let cid = checklist_add(
            &mut projects,
            &mut queue,
            "p1",
            &mid,
            ChecklistItem {
                title: "Survey".into(),
                notes: "Catatan".into(),
                extra,
                ..Default::default()
            },
            "2026-06-01",
        )
        .expect("checklist");
        assert!(cid.starts_with("id-"));
        assert!(queue.is_dirty());
        {
            let item = &find_ms(&projects, "p1", &mid).checklist[0];
            assert_eq!(item.id, cid);
            assert_eq!(item.title, "Survey");
            assert!(!item.is_completed);
            assert_eq!(item.completed_at, None);
            assert_eq!(item.extra.get("customFlag"), Some(&json!(7)));
        }

        assert!(checklist_toggle(&mut projects, &mut queue, "p1", &mid, &cid, "2026-06-10"));
        {
            let item = &find_ms(&projects, "p1", &mid).checklist[0];
            assert!(item.is_completed);
            assert_eq!(item.completed_at.as_deref(), Some("2026-06-10"));
        }
        assert!(checklist_toggle(&mut projects, &mut queue, "p1", &mid, &cid, "2026-06-11"));
        assert!(!find_ms(&projects, "p1", &mid).checklist[0].is_completed);
        assert_eq!(find_ms(&projects, "p1", &mid).checklist[0].completed_at, None);

        assert!(checklist_update(
            &mut projects,
            &mut queue,
            "p1",
            &mid,
            &cid,
            ChecklistItem {
                title: "Survey v2".into(),
                notes: "Catatan v2".into(),
                is_completed: true,
                ..Default::default()
            },
            "2026-06-12"
        ));
        {
            let item = &find_ms(&projects, "p1", &mid).checklist[0];
            assert_eq!(item.title, "Survey v2");
            assert_eq!(item.notes, "Catatan v2");
            assert!(item.is_completed);
            assert_eq!(item.completed_at.as_deref(), Some("2026-06-12"));
            assert_eq!(item.extra.get("customFlag"), Some(&json!(7)));
        }
        assert!(checklist_update(
            &mut projects,
            &mut queue,
            "p1",
            &mid,
            &cid,
            ChecklistItem {
                title: "Survey v2".into(),
                notes: "".into(),
                is_completed: false,
                ..Default::default()
            },
            "2026-06-13"
        ));
        let item = &find_ms(&projects, "p1", &mid).checklist[0];
        assert!(!item.is_completed);
        assert_eq!(item.completed_at, None);

        let completed_id = checklist_add(
            &mut projects,
            &mut queue,
            "p1",
            &mid,
            ChecklistItem {
                title: "Sudah".into(),
                is_completed: true,
                ..Default::default()
            },
            "2026-06-14",
        )
        .expect("checklist selesai");
        assert_eq!(
            find_ms(&projects, "p1", &mid)
                .checklist
                .iter()
                .find(|c| c.id == completed_id)
                .and_then(|c| c.completed_at.as_deref()),
            Some("2026-06-14")
        );

        queue.take_batch(&projects);
        assert!(checklist_delete(&mut projects, &mut queue, "p1", &mid, &cid));
        assert!(queue.is_dirty());
        assert_eq!(find_ms(&projects, "p1", &mid).checklist.len(), 1);

        queue.take_batch(&projects);
        assert!(!checklist_add(
            &mut projects,
            &mut queue,
            "p1",
            "tidak-ada",
            ChecklistItem::default(),
            "2026-06-01"
        )
        .is_some());
        assert!(!checklist_add(
            &mut projects,
            &mut queue,
            "tidak-ada",
            &mid,
            ChecklistItem::default(),
            "2026-06-01"
        )
        .is_some());
        assert!(!checklist_toggle(
            &mut projects,
            &mut queue,
            "p1",
            &mid,
            "tidak-ada",
            "2026-06-01"
        ));
        assert!(!checklist_update(
            &mut projects,
            &mut queue,
            "p1",
            &mid,
            "tidak-ada",
            ChecklistItem::default(),
            "2026-06-01"
        ));
        assert!(!checklist_delete(
            &mut projects,
            &mut queue,
            "p1",
            &mid,
            "tidak-ada"
        ));
        assert!(!checklist_delete(
            &mut projects,
            &mut queue,
            "tidak-ada",
            &mid,
            &completed_id
        ));
        assert!(!queue.is_dirty());
    }

    #[test]
    fn auto_save_state_status_and_unsaved_tracks_queue() {
        let projects = vec![project("A", "Proyek A", "PA", "On Track")];
        let mut queue = SaveQueue::new();
        let mut state = AutoSaveState::new();

        // Status awal idle, belum ada perubahan.
        assert_eq!(state.status(), &SaveStatus::Idle);
        assert!(!state.has_unsaved(&queue));

        // Mark dirty → belum tersimpan walau debounce belum mulai.
        queue.mark_dirty("A");
        assert!(state.has_unsaved(&queue));

        // Saat batch diambil dan dikirim, antrean kosong tetapi masih Saving.
        state.begin_save();
        assert_eq!(state.status(), &SaveStatus::Saving);
        let batch = queue.take_batch(&projects).expect("batch A");
        assert!(!queue.is_dirty());
        assert!(state.has_unsaved(&queue));

        // Sukses dengan antrean kosong → tersimpan, tidak ada unsaved.
        state.mark_saved();
        assert_eq!(state.status(), &SaveStatus::Saved);
        assert!(!state.has_unsaved(&queue));

        // Edit baru saat "Tersimpan" masih tampil → unsaved lagi.
        queue.mark_dirty("A");
        assert!(state.has_unsaved(&queue));
        state.clear_saved();
        assert_eq!(state.status(), &SaveStatus::Idle);
        assert!(state.has_unsaved(&queue));
        drop(batch);
    }

    #[test]
    fn auto_save_retries_max_three_then_error_persists() {
        let projects = vec![project("A", "Proyek A", "PA", "On Track")];
        let mut queue = SaveQueue::new();
        let mut state = AutoSaveState::new();
        queue.mark_dirty("A");

        // Percobaan awal + 3 retry: tiap kegagalan pertama masih menjadwalkan retry.
        for attempt in 1..=MAX_SAVE_RETRIES {
            state.begin_save();
            let batch = queue.take_batch(&projects).expect("batch");
            queue.requeue_failed(batch);
            assert!(state.record_failure(format!("gagal {attempt}")));
            assert_eq!(state.status(), &SaveStatus::Error(format!("gagal {attempt}")));
            assert!(state.is_retrying());
            assert!(!state.is_failed());
            assert_eq!(state.failures(), attempt);
            assert!(state.has_unsaved(&queue), "batch gagal tetap belum tersimpan");
        }

        // Retry ke-3 gagal → error persisten, tidak dijadwalkan retry lagi.
        state.begin_save();
        let batch = queue.take_batch(&projects).expect("batch");
        queue.requeue_failed(batch);
        assert!(!state.record_failure("gagal terakhir".into()));
        assert!(matches!(state.status(), SaveStatus::Error(_)));
        assert!(state.is_failed());
        assert!(!state.is_retrying());
        assert!(state.has_unsaved(&queue));

        // Tombol "Coba lagi" mereset jatah retry dan masuk fase menyimpan.
        state.request_retry();
        assert_eq!(state.status(), &SaveStatus::Saving);
        assert_eq!(state.failures(), 0);
        assert!(!state.is_failed());
        assert!(!state.is_retrying());

        // Tidak ada batch yang bisa dikirim → status Saving berhenti, bukan menggantung.
        state.stop_saving();
        assert_eq!(state.status(), &SaveStatus::Idle);

        // Kegagalan fatal (mis. klien HTTP gagal dibuat) langsung error persisten.
        state.record_fatal_failure("klien gagal".into());
        assert!(state.is_failed());
        assert!(!state.is_retrying());
    }

    #[test]
    fn discard_clears_dirty_and_unsaved_state() {
        let projects = vec![project("A", "Proyek A", "PA", "On Track")];
        let mut queue = SaveQueue::new();
        let mut state = AutoSaveState::new();

        queue.mark_dirty("A");
        state.begin_save();
        let batch = queue.take_batch(&projects).expect("batch");
        queue.requeue_failed(batch);
        state.record_failure("gagal".into());
        assert!(state.has_unsaved(&queue));

        // Buang eksplisit membersihkan dirty dan status error.
        queue.discard_all();
        state.discard();
        assert!(!queue.is_dirty());
        assert!(!state.has_unsaved(&queue));
        assert_eq!(state.status(), &SaveStatus::Idle);
        assert!(queue.take_batch(&projects).is_none());
    }

    #[test]
    fn close_guard_confirms_only_when_dirty_and_handles_choices() {
        let mut guard = CloseGuard::new();
        assert_eq!(guard, CloseGuard::Idle);
        assert!(!guard.is_active());

        // Tidak ada perubahan → boleh langsung tutup tanpa dialog.
        assert_eq!(guard.request_close(false), CloseDecision::CloseNow);
        assert_eq!(guard, CloseGuard::Idle);

        // Ada perubahan → minta konfirmasi.
        assert_eq!(guard.request_close(true), CloseDecision::Confirm);
        assert_eq!(guard, CloseGuard::Confirm);
        assert!(guard.is_active());

        // Batal → tetap di aplikasi.
        assert_eq!(guard.choose(CloseChoice::Cancel), CloseOutcome::Stay);
        assert_eq!(guard, CloseGuard::Idle);

        // Simpan & Keluar sukses → tutup.
        assert_eq!(guard.request_close(true), CloseDecision::Confirm);
        assert_eq!(guard.choose(CloseChoice::SaveAndExit), CloseOutcome::StartSave);
        assert_eq!(guard, CloseGuard::Saving);
        assert_eq!(guard.finish_save(Ok(())), CloseOutcome::CloseNow);
        assert_eq!(guard, CloseGuard::Idle);

        // Batal saat Saving → kembali ke aplikasi; simpan yang selesai belakangan tidak menutup jendela.
        assert_eq!(guard.request_close(true), CloseDecision::Confirm);
        assert_eq!(guard.choose(CloseChoice::SaveAndExit), CloseOutcome::StartSave);
        assert_eq!(guard, CloseGuard::Saving);
        assert_eq!(guard.cancel_saving(), CloseOutcome::Stay);
        assert_eq!(guard, CloseGuard::Idle);
        assert_eq!(guard.finish_save(Ok(())), CloseOutcome::Stay);
        assert_eq!(guard, CloseGuard::Idle);

        // Simpan & Keluar gagal → tawarkan tetap di aplikasi atau buang eksplisit.
        assert_eq!(guard.request_close(true), CloseDecision::Confirm);
        assert_eq!(guard.choose(CloseChoice::SaveAndExit), CloseOutcome::StartSave);
        assert_eq!(
            guard.finish_save(Err("jaringan putus".into())),
            CloseOutcome::SaveFailed("jaringan putus".into())
        );
        assert_eq!(guard, CloseGuard::Failed("jaringan putus".into()));
        assert_eq!(guard.stay_after_failure(), CloseOutcome::Stay);
        assert_eq!(guard, CloseGuard::Idle);

        // Buang Perubahan eksplisit dari dialog konfirmasi → tutup.
        assert_eq!(guard.request_close(true), CloseDecision::Confirm);
        assert_eq!(
            guard.choose(CloseChoice::DiscardChanges),
            CloseOutcome::DiscardAndClose
        );
        assert_eq!(guard, CloseGuard::Idle);

        // Buang eksplisit dari dialog gagal simpan → tutup.
        assert_eq!(guard.request_close(true), CloseDecision::Confirm);
        assert_eq!(guard.choose(CloseChoice::SaveAndExit), CloseOutcome::StartSave);
        assert_eq!(guard.finish_save(Err("gagal".into())), CloseOutcome::SaveFailed("gagal".into()));
        assert_eq!(guard.discard_after_failure(), CloseOutcome::DiscardAndClose);
        assert_eq!(guard, CloseGuard::Idle);
    }

    #[test]
    fn blank_completed_at_filled_but_non_empty_preserved() {
        let mut projects = vec![project("p1", "Proyek", "P1", "On Track")];
        let mut queue = SaveQueue::new();
        let mid = milestone_add(
            &mut projects,
            &mut queue,
            "p1",
            Milestone {
                title: "Riset".into(),
                status: "Selesai".into(),
                completed_at: Some("".into()),
                ..Default::default()
            },
            "2026-06-01",
        )
        .expect("milestone");
        {
            let m = find_ms(&projects, "p1", &mid);
            assert_eq!(m.completed_at.as_deref(), Some("2026-06-01"));
        }
        // Existing completed_at kosong/spasi saat edit status tetap Selesai → diisi today.
        {
            let p = find_project_mut(&mut projects, "p1").expect("proyek");
            let m = find_milestone_mut(&mut p.milestones, &mid).expect("milestone");
            m.completed_at = Some("   ".into());
        }
        assert!(milestone_update(
            &mut projects,
            &mut queue,
            "p1",
            &mid,
            Milestone {
                title: "Riset".into(),
                status: "Selesai".into(),
                ..Default::default()
            },
            "2026-06-20"
        ));
        assert_eq!(
            find_ms(&projects, "p1", &mid).completed_at.as_deref(),
            Some("2026-06-20")
        );
        // Nilai non-kosong dipertahankan.
        assert!(milestone_update(
            &mut projects,
            &mut queue,
            "p1",
            &mid,
            Milestone {
                title: "Riset v2".into(),
                status: "Selesai".into(),
                ..Default::default()
            },
            "2026-06-25"
        ));
        assert_eq!(
            find_ms(&projects, "p1", &mid).completed_at.as_deref(),
            Some("2026-06-20")
        );

        let cid = checklist_add(
            &mut projects,
            &mut queue,
            "p1",
            &mid,
            ChecklistItem {
                title: "Survey".into(),
                is_completed: true,
                completed_at: Some("".into()),
                ..Default::default()
            },
            "2026-06-01",
        )
        .expect("checklist");
        {
            let c = &find_ms(&projects, "p1", &mid).checklist[0];
            assert_eq!(c.completed_at.as_deref(), Some("2026-06-01"));
        }
        {
            let p = find_project_mut(&mut projects, "p1").expect("proyek");
            let m = find_milestone_mut(&mut p.milestones, &mid).expect("milestone");
            let c = m.checklist.iter_mut().find(|c| c.id == cid).expect("item");
            c.completed_at = Some("".into());
        }
        assert!(checklist_update(
            &mut projects,
            &mut queue,
            "p1",
            &mid,
            &cid,
            ChecklistItem {
                title: "Survey".into(),
                is_completed: true,
                ..Default::default()
            },
            "2026-06-22"
        ));
        {
            let c = &find_ms(&projects, "p1", &mid).checklist[0];
            assert_eq!(c.completed_at.as_deref(), Some("2026-06-22"));
        }
        assert!(checklist_update(
            &mut projects,
            &mut queue,
            "p1",
            &mid,
            &cid,
            ChecklistItem {
                title: "Survey v2".into(),
                is_completed: true,
                ..Default::default()
            },
            "2026-06-23"
        ));
        assert_eq!(
            find_ms(&projects, "p1", &mid).checklist[0]
                .completed_at
                .as_deref(),
            Some("2026-06-22")
        );
    }

    #[test]
    fn has_sendable_ignores_unknown_dirty_ids() {
        let projects = vec![project("A", "Proyek A", "PA", "On Track")];
        let mut queue = SaveQueue::new();
        assert!(!queue.has_sendable(&projects));

        queue.mark_dirty("A");
        assert!(queue.has_sendable(&projects));

        let batch = queue.take_batch(&projects).expect("batch A");
        assert_eq!(batch.rows.len(), 1);

        // Id dirty yang tidak ada di daftar proyek tidak boleh memicu loop/retry.
        queue.mark_dirty("tidak-ada");
        assert!(queue.is_dirty());
        assert!(queue.take_batch(&projects).is_none());
        assert!(queue.is_dirty());
        assert!(!queue.has_sendable(&projects));
    }
}
