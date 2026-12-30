use chrono::NaiveDate;

use crate::tools::rnd::model::Project;
use crate::tools::rnd::state::today_wib;
use crate::tools::rnd::tree::flatten;

const DAY_MS: i64 = 86_400_000;
/// Rentang minimum ke depan setelah hari ini, seperti web (30 hari).
const MIN_FUTURE_DAYS: i64 = 30;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TimelineBar {
    pub title: String,
    pub target_date: String,
    pub depth: usize,
    pub left_pct: f64,
    pub width_pct: f64,
    /// "Selesai" | "Berjalan" | "Overdue" | status lain (mis. "Belum mulai").
    pub status: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TimelineData {
    pub lo_ts: i64,
    pub hi_ts: i64,
    pub today_pct: f64,
    pub bars: Vec<TimelineBar>,
}

impl TimelineData {
    pub fn empty() -> Self {
        Self::default()
    }
}

fn parse_ymd(s: &str) -> Option<NaiveDate> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return None;
    }
    NaiveDate::parse_from_str(trimmed, "%Y-%m-%d").ok()
}

fn date_ts(d: NaiveDate) -> i64 {
    d.and_hms_opt(0, 0, 0)
        .map(|dt| dt.and_utc().timestamp_millis())
        .unwrap_or(0)
}

/// Posisi bar timeline per milestone bertanggal, meniru `TimelineView` web.
/// `today` berformat `YYYY-MM-DD`; bila tidak valid jatuh ke hari ini WIB.
pub fn timeline_bars(project: &Project, today: &str) -> TimelineData {
    let today_date = parse_ymd(today)
        .or_else(|| parse_ymd(&today_wib()))
        .unwrap_or_default();
    let today_ts = date_ts(today_date);
    let today_str = today_date.format("%Y-%m-%d").to_string();

    let mut dated: Vec<(i64, &str, usize, &crate::tools::rnd::model::Milestone)> = Vec::new();
    for (depth, m) in flatten(&project.milestones) {
        if let Some(d) = parse_ymd(&m.target_date) {
            dated.push((date_ts(d), m.target_date.trim(), depth, m));
        }
    }

    let mut dates: Vec<i64> = dated.iter().map(|(ts, _, _, _)| *ts).collect();
    if let Some(start) = parse_ymd(&project.start_date) {
        dates.push(date_ts(start));
    }
    if dates.is_empty() {
        return TimelineData::empty();
    }

    let lo = dates
        .iter()
        .copied()
        .min()
        .map(|d| d.min(today_ts))
        .unwrap_or(today_ts);
    let hi = dates
        .iter()
        .copied()
        .max()
        .map(|d| d.max(today_ts + MIN_FUTURE_DAYS * DAY_MS))
        .unwrap_or(today_ts + MIN_FUTURE_DAYS * DAY_MS);
    let span = (hi - lo).max(1) as f64;
    let pos = |ts: i64| ((ts - lo) as f64 / span) * 100.0;

    dated.sort_by(|a, b| a.0.cmp(&b.0));

    let bars = dated
        .into_iter()
        .map(|(end, target_ymd, depth, m)| {
            let start = end.min(today_ts);
            let left = pos(lo.max(start)).clamp(0.0, 98.0);
            let width = (pos(lo.max(end)) - left).min(98.0 - left).max(2.0);
            let status = if m.status == "Selesai" {
                "Selesai"
            } else if m.status == "Berjalan" {
                "Berjalan"
            } else if target_ymd < today_str.as_str() {
                "Overdue"
            } else if m.status.trim().is_empty() {
                "Belum mulai"
            } else {
                m.status.as_str()
            };
            TimelineBar {
                title: m.title.clone(),
                target_date: target_ymd.to_string(),
                depth,
                left_pct: left,
                width_pct: width,
                status: status.to_string(),
            }
        })
        .collect();

    TimelineData {
        lo_ts: lo,
        hi_ts: hi,
        today_pct: pos(today_ts).clamp(0.0, 100.0),
        bars,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::rnd::model::Milestone;
    use chrono::NaiveDate;

    fn day_ts(ymd: &str) -> i64 {
        NaiveDate::parse_from_str(ymd, "%Y-%m-%d")
            .expect("tanggal uji valid")
            .and_hms_opt(0, 0, 0)
            .expect("tengah malam valid")
            .and_utc()
            .timestamp_millis()
    }

    fn ms(id: &str, title: &str, status: &str, target: &str) -> Milestone {
        Milestone {
            id: id.into(),
            title: title.into(),
            status: status.into(),
            target_date: target.into(),
            ..Default::default()
        }
    }

    #[test]
    fn three_status_dated_milestones_produce_bars_within_range() {
        let project = Project {
            id: "p1".into(),
            name: "Proyek Uji".into(),
            start_date: "2026-01-15".into(),
            milestones: vec![
                ms("m1", "Riset", "Selesai", "2026-02-01"),
                ms("m2", "Bangun", "Berjalan", "2026-07-15"),
                ms("m3", "Rilis", "Belum mulai", "2026-12-01"),
                ms("m4", "Tanpa tanggal", "Berjalan", ""),
                ms("m5", "Tanggal rusak", "Berjalan", "2026-13-45"),
            ],
            ..Default::default()
        };

        let tl = timeline_bars(&project, "2026-06-01");
        let today = day_ts("2026-06-01");

        assert_eq!(tl.bars.len(), 3);
        let titles: Vec<&str> = tl.bars.iter().map(|b| b.title.as_str()).collect();
        assert_eq!(titles, vec!["Riset", "Bangun", "Rilis"]);

        assert!(tl.lo_ts <= today, "lo_ts harus <= today");
        assert!(tl.hi_ts >= today, "hi_ts harus >= today");
        assert!(
            (0.0..=100.0).contains(&tl.today_pct),
            "today_pct di luar 0..=100: {}",
            tl.today_pct
        );
        assert!(tl.hi_ts > tl.lo_ts);

        for bar in &tl.bars {
            assert!(
                (0.0..=100.0).contains(&bar.left_pct),
                "left_pct di luar 0..=100: {}",
                bar.left_pct
            );
            assert!(
                (0.0..=100.0).contains(&bar.width_pct),
                "width_pct di luar 0..=100: {}",
                bar.width_pct
            );
            assert!(
                bar.left_pct + bar.width_pct <= 100.0 + 1e-9,
                "bar melewati 100%: {} + {}",
                bar.left_pct,
                bar.width_pct
            );
            assert!(!bar.status.is_empty());
        }

        assert_eq!(tl.bars[0].status, "Selesai");
        assert_eq!(tl.bars[1].status, "Berjalan");
        assert_eq!(tl.bars[2].status, "Belum mulai");
    }

    #[test]
    fn invalid_dates_are_ignored_without_panic() {
        let project = Project {
            start_date: "bukan-tanggal".into(),
            milestones: vec![
                ms("m1", "Kosong", "Berjalan", ""),
                ms("m2", "Rusak", "Berjalan", "2026-02-30"),
                ms("m3", "Ngawur", "Berjalan", "besok"),
                ms("m4", "Valid", "Selesai", "2026-03-10"),
            ],
            ..Default::default()
        };

        let tl = timeline_bars(&project, "2026-06-01");
        assert_eq!(tl.bars.len(), 1);
        assert_eq!(tl.bars[0].title, "Valid");

        // Tanggal hari ini invalid tidak boleh panic.
        let _ = timeline_bars(&project, "bukan-hari-ini");
        let _ = timeline_bars(&project, "");
    }

    #[test]
    fn no_dates_gives_empty_timeline() {
        let project = Project {
            id: "p2".into(),
            name: "Tanpa tanggal".into(),
            milestones: vec![ms("m1", "Tanpa tanggal", "Berjalan", "")],
            ..Default::default()
        };
        let tl = timeline_bars(&project, "2026-06-01");
        assert!(tl.bars.is_empty());
        assert_eq!(tl, TimelineData::empty());
        assert!(timeline_bars(&Project::default(), "2026-06-01").bars.is_empty());
    }

    #[test]
    fn nested_milestones_included_and_overdue_marked() {
        let project = Project {
            milestones: vec![Milestone {
                id: "root".into(),
                title: "Induk".into(),
                status: "Berjalan".into(),
                target_date: "2026-05-01".into(),
                children: vec![ms("child", "Anak", "Belum mulai", "2026-04-01")],
                ..Default::default()
            }],
            ..Default::default()
        };

        let tl = timeline_bars(&project, "2026-06-01");
        let titles: Vec<&str> = tl.bars.iter().map(|b| b.title.as_str()).collect();
        assert_eq!(titles, vec!["Anak", "Induk"]);
        // Status "Berjalan" tetap biru seperti web; "Belum mulai" lewat target jadi Overdue.
        assert_eq!(tl.bars[0].status, "Overdue");
        assert_eq!(tl.bars[1].status, "Berjalan");
        assert!(tl.lo_ts <= day_ts("2026-04-01"));
    }
}
