use super::*;
use chrono::TimeZone;

fn at(year: i32, month: u32, day: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(year, month, day, 12, 0, 0).unwrap()
}

fn month(value: &str) -> YearMonth {
    value.parse().unwrap()
}

#[test]
fn zero_fills_months_without_rows() {
    let stats = monthly_statistics(month("2026-01"), month("2026-03"), 5, []);
    assert_eq!(stats.months.len(), 3);
    assert_eq!(
        stats
            .months
            .iter()
            .map(|m| m.month.as_str())
            .collect::<Vec<_>>(),
        ["2026-01", "2026-02", "2026-03"]
    );
    for bucket in &stats.months {
        assert_eq!(bucket.total, 0);
        assert_eq!(bucket.rating_histogram, [0; 6]);
        assert_eq!(bucket.average_rating, 0.0);
    }
    assert_eq!(stats.total, 0);
    assert_eq!(stats.average_rating, 0.0);
}

#[test]
fn buckets_rows_by_month_and_rating() {
    let stats = monthly_statistics(
        month("2026-01"),
        month("2026-02"),
        5,
        [
            (at(2026, 1, 2), 5),
            (at(2026, 1, 20), 3),
            (at(2026, 1, 31), 5),
            (at(2026, 2, 1), 1),
            // Outside the requested range.
            (at(2025, 12, 31), 4),
            (at(2026, 3, 1), 2),
        ],
    );

    let january = &stats.months[0];
    assert_eq!(january.month, "2026-01");
    assert_eq!(january.total, 3);
    assert_eq!(january.rating_histogram, [0, 0, 0, 1, 0, 2]);
    assert!((january.average_rating - 13.0 / 3.0).abs() < f64::EPSILON);

    let february = &stats.months[1];
    assert_eq!(february.total, 1);
    assert_eq!(february.rating_histogram, [0, 1, 0, 0, 0, 0]);

    assert_eq!(stats.total, 4);
    assert!((stats.average_rating - 14.0 / 4.0).abs() < f64::EPSILON);
}

#[test]
fn month_boundaries_are_inclusive_exclusive() {
    let stats = monthly_statistics(
        month("2026-01"),
        month("2026-01"),
        5,
        [
            // Last instant of the month: included.
            (Utc.with_ymd_and_hms(2026, 1, 31, 23, 59, 59).unwrap(), 5),
            // First instant of the next month: excluded.
            (Utc.with_ymd_and_hms(2026, 2, 1, 0, 0, 0).unwrap(), 4),
        ],
    );

    assert_eq!(stats.months[0].total, 1);
    assert_eq!(stats.months[0].rating_histogram[5], 1);
}

#[test]
fn out_of_range_ratings_are_clamped_in_the_histogram() {
    let stats = monthly_statistics(
        month("2026-01"),
        month("2026-01"),
        5,
        [(at(2026, 1, 1), 9), (at(2026, 1, 1), -3)],
    );

    assert_eq!(stats.months[0].total, 2);
    assert_eq!(stats.months[0].rating_histogram[5], 1);
    assert_eq!(stats.months[0].rating_histogram[0], 1);
    assert_eq!(stats.months[0].rating_histogram.iter().sum::<i64>(), 2);
}

#[test]
fn supports_a_full_year() {
    let stats = monthly_statistics(month("2026-01"), month("2026-12"), 5, []);
    assert_eq!(stats.months.len(), 12);
    assert_eq!(stats.months[11].month, "2026-12");
}

#[test]
fn histogram_follows_the_configured_max_rating() {
    let stats = monthly_statistics(
        month("2026-01"),
        month("2026-01"),
        8,
        [
            (at(2026, 1, 1), 8),
            (at(2026, 1, 2), 0),
            (at(2026, 1, 3), 4),
        ],
    );

    assert_eq!(stats.months[0].rating_histogram.len(), 9);
    assert_eq!(stats.months[0].rating_histogram[8], 1);
    assert_eq!(stats.months[0].rating_histogram[4], 1);
    assert_eq!(stats.months[0].rating_histogram[0], 1);
}
