use chrono::{DateTime, FixedOffset, NaiveDate, Utc};

const WIB_OFFSET_SECS: i32 = 7 * 3600;
const MONTHS_ID: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des",
];

/// Zona waktu Asia/Jakarta (WIB, UTC+7).
pub fn wib_offset() -> FixedOffset {
    FixedOffset::east_opt(WIB_OFFSET_SECS).unwrap_or_else(|| FixedOffset::east_opt(0).expect("offset 0 valid"))
}

pub fn now_wib() -> DateTime<FixedOffset> {
    Utc::now().with_timezone(&wib_offset())
}

/// Tanggal hari ini dalam WIB, format `YYYY-MM-DD`.
pub fn today_wib() -> String {
    now_wib().format("%Y-%m-%d").to_string()
}

/// Format tanggal ringkas gaya Indonesia: `20 Sep`.
pub fn format_short_id(date: NaiveDate) -> String {
    use chrono::Datelike;
    let month = MONTHS_ID
        .get(date.month0() as usize)
        .copied()
        .unwrap_or("Jan");
    format!("{} {}", date.day(), month)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn today_matches_wib_date() {
        let wib = Utc::now().with_timezone(&wib_offset());
        assert_eq!(today_wib(), wib.format("%Y-%m-%d").to_string());
    }

    #[test]
    fn short_date_uses_indonesian_month() {
        let d = NaiveDate::from_ymd_opt(2026, 9, 20).expect("tanggal valid");
        assert_eq!(format_short_id(d), "20 Sep");
        let d2 = NaiveDate::from_ymd_opt(2026, 12, 1).expect("tanggal valid");
        assert_eq!(format_short_id(d2), "1 Des");
    }

    #[test]
    fn wib_offset_is_plus_seven_hours() {
        assert_eq!(wib_offset().local_minus_utc(), 7 * 3600);
    }
}
