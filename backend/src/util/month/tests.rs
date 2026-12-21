use super::*;
use chrono::TimeZone;

#[test]
fn parses_valid_months() {
    assert_eq!(
        "2026-01".parse::<YearMonth>().unwrap(),
        YearMonth {
            year: 2026,
            month: 1
        }
    );
    assert_eq!(
        "9999-12".parse::<YearMonth>().unwrap(),
        YearMonth {
            year: 9999,
            month: 12
        }
    );
    assert_eq!(
        "0001-01".parse::<YearMonth>().unwrap().to_string(),
        "0001-01"
    );
}

#[test]
fn rejects_invalid_months() {
    for value in [
        "",
        "2026",
        "2026-1",
        "2026-01-01",
        "26-01",
        "2026-00",
        "2026-13",
        "0000-01",
        "10000-01",
        "abcd-01",
        "2026-ab",
        " 2026-01",
        "2026-01 ",
    ] {
        assert!(
            value.parse::<YearMonth>().is_err(),
            "`{value}` must be rejected"
        );
    }
}

#[test]
fn month_boundaries_are_utc() {
    let january: YearMonth = "2026-01".parse().unwrap();
    assert_eq!(
        january.start(),
        Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap()
    );
    assert_eq!(
        january.end_exclusive(),
        Utc.with_ymd_and_hms(2026, 2, 1, 0, 0, 0).unwrap()
    );

    let december: YearMonth = "2026-12".parse().unwrap();
    assert_eq!(
        december.end_exclusive(),
        Utc.with_ymd_and_hms(2027, 1, 1, 0, 0, 0).unwrap()
    );
}

#[test]
fn from_date_uses_the_utc_month() {
    let date = Utc.with_ymd_and_hms(2026, 3, 31, 23, 59, 59).unwrap();
    assert_eq!(
        YearMonth::from_date(date),
        YearMonth {
            year: 2026,
            month: 3
        }
    );
}

#[test]
fn counts_inclusive_months() {
    let jan: YearMonth = "2026-01".parse().unwrap();
    let dec: YearMonth = "2026-12".parse().unwrap();
    let next_jan: YearMonth = "2027-01".parse().unwrap();

    assert_eq!(jan.inclusive_months_to(jan), 1);
    assert_eq!(jan.inclusive_months_to(dec), 12);
    assert_eq!(jan.inclusive_months_to(next_jan), 13);
    assert!(dec.inclusive_months_to(jan) <= 0);
}
