use crate::tools::rnd::model::{Milestone, Project};
use serde_json::Value;

/// Daftar milestone pre-order beserta kedalamannya (root = 0).
pub fn flatten(nodes: &[Milestone]) -> Vec<(usize, &Milestone)> {
    fn walk<'a>(nodes: &'a [Milestone], depth: usize, out: &mut Vec<(usize, &'a Milestone)>) {
        for m in nodes {
            out.push((depth, m));
            walk(&m.children, depth + 1, out);
        }
    }
    let mut out = Vec::new();
    walk(nodes, 0, &mut out);
    out
}

pub fn find_milestone_mut<'a>(nodes: &'a mut [Milestone], id: &str) -> Option<&'a mut Milestone> {
    for m in nodes.iter_mut() {
        if m.id == id {
            return Some(m);
        }
        if let Some(found) = find_milestone_mut(&mut m.children, id) {
            return Some(found);
        }
    }
    None
}

pub fn update_milestone(
    nodes: &mut [Milestone],
    id: &str,
    f: impl FnOnce(&mut Milestone),
) -> bool {
    if let Some(m) = find_milestone_mut(nodes, id) {
        f(m);
        true
    } else {
        false
    }
}

pub fn remove_milestone(nodes: &mut Vec<Milestone>, id: &str) -> bool {
    if let Some(pos) = nodes.iter().position(|m| m.id == id) {
        nodes.remove(pos);
        return true;
    }
    for m in nodes.iter_mut() {
        if remove_milestone(&mut m.children, id) {
            return true;
        }
    }
    false
}

pub fn toggle_checklist(m: &mut Milestone, item_id: &str, today: &str) -> bool {
    if let Some(item) = m.checklist.iter_mut().find(|c| c.id == item_id) {
        item.is_completed = !item.is_completed;
        item.completed_at = item.is_completed.then(|| today.to_string());
        true
    } else {
        false
    }
}

pub fn soft_delete(p: &mut Project, now_iso: &str) {
    p.trashed_at = Some(now_iso.to_string());
}

pub fn visible_projects(projects: &[Project]) -> Vec<&Project> {
    projects.iter().filter(|p| !p.is_trashed()).collect()
}

/// `autoStatus` disimpan di `extra` (bisa bool atau string boolish).
fn auto_status_enabled(p: &Project) -> bool {
    match p.extra.get("autoStatus") {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => matches!(
            s.trim().to_ascii_lowercase().as_str(),
            "true" | "1" | "yes"
        ),
        _ => false,
    }
}

/// Meniru `effectiveStatus()` web; `today` format `YYYY-MM-DD`.
pub fn effective_status<'a>(p: &'a Project, today: &str) -> &'a str {
    if !auto_status_enabled(p) {
        return &p.status;
    }
    let all = flatten(&p.milestones);
    let all_done = !all.is_empty() && all.iter().all(|(_, m)| m.status == "Selesai");
    if all_done {
        return "Done";
    }
    let any_overdue = all.iter().any(|(_, m)| {
        !m.target_date.is_empty() && m.target_date.as_str() < today && m.status != "Selesai"
    });
    if any_overdue {
        return "At Risk";
    }
    &p.status
}

/// `(selesai, total)` seluruh item checklist di semua milestone.
pub fn checklist_progress(p: &Project) -> (usize, usize) {
    let mut done = 0;
    let mut total = 0;
    for (_, m) in flatten(&p.milestones) {
        for c in &m.checklist {
            total += 1;
            if c.is_completed {
                done += 1;
            }
        }
    }
    (done, total)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::rnd::model::{ChecklistItem, Milestone, Project};
    use serde_json::json;

    fn ms(id: &str, status: &str, target: &str) -> Milestone {
        Milestone {
            id: id.into(),
            title: format!("MS {id}"),
            status: status.into(),
            target_date: target.into(),
            ..Default::default()
        }
    }

    fn item(id: &str, done: bool) -> ChecklistItem {
        ChecklistItem {
            id: id.into(),
            title: format!("Item {id}"),
            is_completed: done,
            ..Default::default()
        }
    }

    fn project(id: &str, status: &str) -> Project {
        Project {
            id: id.into(),
            name: format!("Proyek {id}"),
            status: status.into(),
            ..Default::default()
        }
    }

    #[test]
    fn update_child_at_depth_two_and_insert_child() {
        let mut nodes = vec![Milestone {
            id: "root".into(),
            children: vec![Milestone {
                id: "child".into(),
                children: vec![ms("grand", "Berjalan", "")],
                ..Default::default()
            }],
            ..Default::default()
        }];

        assert!(update_milestone(&mut nodes, "grand", |m| {
            m.status = "Selesai".into();
            m.completed_at = Some("2026-04-01".into());
        }));

        {
            let grand = find_milestone_mut(&mut nodes, "grand").expect("anak depth 2");
            assert_eq!(grand.status, "Selesai");
            assert_eq!(grand.completed_at.as_deref(), Some("2026-04-01"));
            grand.children.push(ms("great", "Baru", ""));
        }

        let flat = flatten(&nodes);
        let ids: Vec<(usize, &str)> = flat.iter().map(|(d, m)| (*d, m.id.as_str())).collect();
        assert_eq!(
            ids,
            vec![
                (0, "root"),
                (1, "child"),
                (2, "grand"),
                (3, "great"),
            ]
        );

        assert!(find_milestone_mut(&mut nodes, "tidak-ada").is_none());
        assert!(!update_milestone(&mut nodes, "tidak-ada", |_| {
            panic!("closure tidak boleh dipanggil untuk id tak dikenal")
        }));
    }

    #[test]
    fn remove_milestone_removes_subtree() {
        let mut nodes = vec![
            ms("a", "Berjalan", ""),
            Milestone {
                id: "b".into(),
                children: vec![
                    ms("b1", "", ""),
                    Milestone {
                        id: "b2".into(),
                        children: vec![ms("b2a", "", "")],
                        ..Default::default()
                    },
                ],
                ..Default::default()
            },
        ];

        assert!(remove_milestone(&mut nodes, "b"));
        assert_eq!(
            flatten(&nodes)
                .iter()
                .map(|(_, m)| m.id.as_str())
                .collect::<Vec<_>>(),
            vec!["a"]
        );
        assert!(!remove_milestone(&mut nodes, "b1"));
        assert!(!remove_milestone(&mut nodes, "b2a"));
        assert!(remove_milestone(&mut nodes, "a"));
        assert!(nodes.is_empty());
        assert!(!remove_milestone(&mut nodes, "a"));
    }

    #[test]
    fn remove_nested_milestone_keeps_siblings() {
        let mut nodes = vec![Milestone {
            id: "root".into(),
            children: vec![
                ms("c1", "", ""),
                Milestone {
                    id: "c2".into(),
                    children: vec![ms("c2a", "", "")],
                    ..Default::default()
                },
                ms("c3", "", ""),
            ],
            ..Default::default()
        }];

        assert!(remove_milestone(&mut nodes, "c2"));
        assert_eq!(
            flatten(&nodes)
                .iter()
                .map(|(_, m)| m.id.as_str())
                .collect::<Vec<_>>(),
            vec!["root", "c1", "c3"]
        );
    }

    #[test]
    fn toggle_checklist_sets_and_clears_completed_at() {
        let mut m = Milestone {
            id: "m1".into(),
            checklist: vec![item("c1", false), item("c2", true)],
            ..Default::default()
        };

        assert!(toggle_checklist(&mut m, "c1", "2026-05-20"));
        assert!(m.checklist[0].is_completed);
        assert_eq!(m.checklist[0].completed_at.as_deref(), Some("2026-05-20"));

        assert!(toggle_checklist(&mut m, "c1", "2026-05-21"));
        assert!(!m.checklist[0].is_completed);
        assert_eq!(m.checklist[0].completed_at, None);

        assert!(m.checklist[1].is_completed);
        assert_eq!(m.checklist[1].completed_at, None);

        assert!(!toggle_checklist(&mut m, "tidak-ada", "2026-05-20"));
        assert!(!m.checklist[0].is_completed);
    }

    #[test]
    fn soft_delete_and_visible_projects() {
        let mut a = project("a", "Ideation");
        let b = project("b", "Ideation");
        let mut c = project("c", "Ideation");
        c.archived = true;

        soft_delete(&mut a, "2026-06-01T03:15:00.000Z");
        assert_eq!(
            a.trashed_at.as_deref(),
            Some("2026-06-01T03:15:00.000Z")
        );
        assert!(a.is_trashed());

        let projects = vec![a, b, c];
        let visible: Vec<&str> = visible_projects(&projects)
            .iter()
            .map(|p| p.id.as_str())
            .collect();
        assert_eq!(visible, vec!["b", "c"]);
    }

    #[test]
    fn effective_status_done_when_all_milestones_selesai() {
        let mut p = project("p", "On Track");
        p.extra.insert("autoStatus".into(), json!(true));
        p.milestones = vec![Milestone {
            id: "m1".into(),
            status: "Selesai".into(),
            children: vec![ms("m1a", "Selesai", "")],
            ..Default::default()
        }];
        assert_eq!(effective_status(&p, "2026-06-01"), "Done");

        p.milestones.clear();
        assert_eq!(effective_status(&p, "2026-06-01"), "On Track");

        p.milestones = vec![Milestone {
            id: "m1".into(),
            status: "Selesai".into(),
            children: vec![ms("m1a", "Berjalan", "2026-07-01")],
            ..Default::default()
        }];
        assert_eq!(effective_status(&p, "2026-06-01"), "On Track");
    }

    #[test]
    fn effective_status_at_risk_and_overdue_rules() {
        let mut p = project("p", "On Track");
        p.extra.insert("autoStatus".into(), json!(true));
        p.milestones = vec![Milestone {
            id: "m1".into(),
            status: "Selesai".into(),
            children: vec![ms("m1a", "Berjalan", "2026-05-31")],
            ..Default::default()
        }];
        assert_eq!(effective_status(&p, "2026-06-01"), "At Risk");

        p.milestones = vec![ms("m1", "Berjalan", "2026-06-01")];
        assert_eq!(effective_status(&p, "2026-06-01"), "On Track");

        p.milestones = vec![ms("m1", "Selesai", "2026-01-01")];
        assert_eq!(effective_status(&p, "2026-06-01"), "Done");
    }

    #[test]
    fn effective_status_respects_auto_status_flag() {
        let mut p = project("p", "Ideation");
        p.milestones = vec![ms("m1", "Selesai", "2026-01-01")];
        assert_eq!(effective_status(&p, "2026-06-01"), "Ideation");

        p.extra.insert("autoStatus".into(), json!(false));
        assert_eq!(effective_status(&p, "2026-06-01"), "Ideation");

        p.milestones = vec![ms("m1", "Berjalan", "2026-01-01")];
        p.extra.insert("autoStatus".into(), json!("true"));
        assert_eq!(effective_status(&p, "2026-06-01"), "At Risk");

        p.extra.insert("autoStatus".into(), json!("false"));
        assert_eq!(effective_status(&p, "2026-06-01"), "Ideation");

        p.extra.insert("autoStatus".into(), json!(" true "));
        assert_eq!(effective_status(&p, "2026-06-01"), "At Risk");
    }

    #[test]
    fn checklist_progress_counts_nested_items() {
        let mut p = project("p", "On Track");
        p.milestones = vec![Milestone {
            id: "m1".into(),
            checklist: vec![item("c1", true), item("c2", false)],
            children: vec![Milestone {
                id: "m1a".into(),
                checklist: vec![item("c3", true), item("c4", true), item("c5", false)],
                ..Default::default()
            }],
            ..Default::default()
        }];
        assert_eq!(checklist_progress(&p), (3, 5));

        p.milestones.clear();
        assert_eq!(checklist_progress(&p), (0, 0));
    }
}
