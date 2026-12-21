//! Per-month aggregates for the statistics endpoint.

use chrono::{DateTime, Utc};

use crate::{
    proto::{MonthlyStatistics, StatisticsResponse},
    util::month::YearMonth,
};

/// Number of rating buckets (0..=5).
pub const RATING_BUCKETS: usize = 6;

/// Aggregate per-month statistics for the inclusive range `from..=to`.
///
/// Months without rows are present with zeroes; rows outside the range are
/// ignored. Ratings outside 0..=5 (legacy data) are clamped into the
/// histogram but still count towards the average and total.
pub fn monthly_statistics(
    from: YearMonth,
    to: YearMonth,
    rows: impl IntoIterator<Item = (DateTime<Utc>, i32)>,
) -> StatisticsResponse {
    let mut months = Vec::new();
    let mut month = from;
    loop {
        months.push(MonthlyStatistics {
            month: month.to_string(),
            total: 0,
            rating_histogram: vec![0; RATING_BUCKETS],
            average_rating: 0.0,
        });
        if month == to {
            break;
        }
        month = month.next();
    }

    let index_of = |month: YearMonth| -> Option<usize> {
        if month < from || month > to {
            return None;
        }
        usize::try_from(from.inclusive_months_to(month) - 1).ok()
    };

    let mut rating_sums = vec![0i64; months.len()];
    for (date, rating) in rows {
        let Some(index) = index_of(YearMonth::from_date(date)) else {
            continue;
        };
        let bucket = &mut months[index];
        bucket.total += 1;
        rating_sums[index] += i64::from(rating);
        let slot = rating.clamp(0, (RATING_BUCKETS - 1) as i32) as usize;
        bucket.rating_histogram[slot] += 1;
    }

    let total: i64 = months.iter().map(|month| month.total).sum();
    let rating_sum: i64 = rating_sums.iter().sum();
    for (bucket, sum) in months.iter_mut().zip(&rating_sums) {
        if bucket.total > 0 {
            bucket.average_rating = *sum as f64 / bucket.total as f64;
        }
    }

    StatisticsResponse {
        months,
        total,
        average_rating: if total > 0 {
            rating_sum as f64 / total as f64
        } else {
            0.0
        },
    }
}

#[cfg(test)]
mod tests;
