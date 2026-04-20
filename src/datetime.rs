use std::collections::HashMap;

/// Takes an array of numeric dates and tries to understand if the days come
/// before the month or the other way around by checking if numbers go above
/// `12`.
///
/// Output is `true` if days are first, `false` if they are second, or `None` if
/// it failed to understand the order.
pub fn check_above_12(numeric_dates: &[Vec<i32>]) -> Option<bool> {
    if numeric_dates.iter().any(|d| index_above_value(0, 12)(d)) {
        return Some(true);
    }
    if numeric_dates.iter().any(|d| index_above_value(1, 12)(d)) {
        return Some(false);
    }
    None
}

/// Takes an array of numeric dates and tries to understand if the days come
/// before the month or the other way around by checking if a set of numbers
/// during the same year decrease at some point.
///
/// If it does it's probably the days since months can only increase in a given
/// year.
///
/// Output is `true` if days are first, `false` if they are second, or `None` if
/// it failed to understand the order.
pub fn check_decreasing(numeric_dates: &[Vec<i32>]) -> Option<bool> {
    let dates_by_year = group_array_by_value_at_index(numeric_dates, 2);
    let results: Vec<Option<bool>> = dates_by_year
        .iter()
        .map(|dates| {
            let days_first = dates.windows(2).any(|w| is_negative(w[1][0] - w[0][0]));
            if days_first {
                return Some(true);
            }

            let days_second = dates.windows(2).any(|w| is_negative(w[1][1] - w[0][1]));
            if days_second {
                return Some(false);
            }

            None
        })
        .collect();

    if results.iter().any(|&r| r == Some(true)) {
        return Some(true);
    }
    if results.iter().any(|&r| r == Some(false)) {
        return Some(false);
    }

    None
}

/// Takes an array of numeric dates and tries to understand if the days come
/// before the month or the other way around by looking at which number changes
/// more frequently.
///
/// Output is `true` if days are first, `false` if they are second, or `None` if
/// it failed to understand the order.
pub fn change_frequency_analysis(numeric_dates: &[Vec<i32>]) -> Option<bool> {
    let diffs: Vec<Vec<i32>> = numeric_dates
        .windows(2)
        .map(|w| {
            w[1].iter()
                .zip(w[0].iter())
                .map(|(a, b)| (a - b).abs())
                .collect()
        })
        .collect();

    let (first, second) = diffs.iter().fold((0, 0), |(mut acc_f, mut acc_s), diff| {
        acc_f += diff[0];
        acc_s += diff[1];
        (acc_f, acc_s)
    });

    if first > second {
        return Some(true);
    }
    if first < second {
        return Some(false);
    }

    None
}

/// Takes an array of numeric dates and tries to understand if the days come
/// before the month or the other way around by running the dates through various
/// checks.
///
/// Output is `true` if days are first, `false` if they are second, or `None` if
/// it failed to understand the order.
pub fn days_before_months(numeric_dates: &[Vec<i32>]) -> Option<bool> {
    check_above_12(numeric_dates)
        .or_else(|| check_decreasing(numeric_dates))
        .or_else(|| change_frequency_analysis(numeric_dates))
}

pub fn order_date_components(date: &str) -> (u32, u32, i32) {
    let mut iter = date
        .split(|c: char| c == '-' || c == '/' || c == '.')
        .map(str::trim);
    let a = iter.next().unwrap_or("");
    let b = iter.next().unwrap_or("");
    let c = iter.next().unwrap_or("");

    let max_len = a.len().max(b.len()).max(c.len());

    let (first_s, second_s, year_s) = if c.len() == max_len {
        (a, b, c)
    } else if b.len() == max_len {
        (a, c, b)
    } else {
        (b, c, a)
    };

    let first: u32 = first_s.parse().unwrap_or(1);
    let second: u32 = second_s.parse().unwrap_or(1);
    let year_raw: i32 = year_s.parse().unwrap_or(1970);
    let year = if year_s.len() <= 2 { 2000 + year_raw } else { year_raw };

    (first, second, year)
}

pub fn parse_time_components(time: &str) -> (u32, u32, u32) {
    let mut iter = time.split(|c: char| c == ':' || c == '.');
    let h = iter.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let m = iter.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let s = iter.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    (h, m, s)
}

pub fn apply_ampm(hour: u32, ampm: &str) -> u32 {
    let base = if hour == 12 { 0 } else { hour };
    if ampm == "PM" { base + 12 } else { base }
}

/// Normalizes `am` / `a.m.` / etc. to `AM` (uppercase, no other characters).
pub fn normalize_ampm(ampm: &str) -> String {
    ampm.chars()
        .filter(|c| c.is_alphabetic())
        .flat_map(|c| c.to_uppercase())
        .collect()
}

/// Checks that the number at a certain index of an array is greater than a
/// certain value.
pub fn index_above_value(index: usize, value: i32) -> impl Fn(&[i32]) -> bool {
    move |array: &[i32]| array[index] > value
}

/// Returns `true` for a negative number, `false` otherwise.
///
/// `0` and `-0` are considered positive.
pub fn is_negative(number: i32) -> bool {
    number < 0
}

/// Takes an array of arrays and an index and groups the inner arrays by the
/// value at the index provided.
pub fn group_array_by_value_at_index<T: Clone>(array: &[Vec<T>], index: usize) -> Vec<Vec<Vec<T>>>
where
    T: std::cmp::Eq + std::hash::Hash,
{
    let mut map: HashMap<&T, Vec<Vec<T>>> = HashMap::new();

    for item in array {
        map.entry(&item[index]).or_default().push(item.clone());
    }

    map.into_values().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_check_above_12() {
        let days_first = vec![vec![3, 6, 2017], vec![13, 11, 2017], vec![26, 12, 2017]];
        let months_first = vec![vec![4, 2, 2017], vec![6, 11, 2017], vec![12, 13, 2017]];
        let undetectable = vec![vec![4, 6, 2017], vec![11, 10, 2017], vec![12, 12, 2017]];

        assert_eq!(check_above_12(&days_first), Some(true));
        assert_eq!(check_above_12(&months_first), Some(false));
        assert_eq!(check_above_12(&undetectable), None);
    }

    #[test]
    fn test_check_decreasing() {
        let days_first = vec![vec![8, 3, 2017], vec![10, 5, 2017], vec![6, 9, 2017]];
        let months_first = vec![vec![6, 3, 2017], vec![8, 5, 2017], vec![9, 4, 2017]];
        let undetectable = vec![vec![1, 1, 2017], vec![3, 3, 2017], vec![6, 6, 2017]];
        let different_years1 = vec![vec![8, 3, 2017], vec![7, 5, 2017], vec![6, 9, 2018]];
        let different_years2 = vec![vec![8, 3, 2017], vec![10, 2, 2017], vec![6, 9, 2018]];
        let different_years3 = vec![vec![8, 3, 2017], vec![10, 5, 2017], vec![6, 9, 2018]];

        assert_eq!(check_decreasing(&days_first), Some(true));
        assert_eq!(check_decreasing(&months_first), Some(false));
        assert_eq!(check_decreasing(&undetectable), None);
        assert_eq!(check_decreasing(&different_years1), Some(true));
        assert_eq!(check_decreasing(&different_years2), Some(false));
        assert_eq!(check_decreasing(&different_years3), None);
    }

    #[test]
    fn test_change_frequency_analysis() {
        let days_first = vec![vec![3, 4, 2017], vec![7, 5, 2017], vec![11, 6, 2017]];
        let months_first = vec![vec![1, 1, 2017], vec![1, 3, 2017], vec![2, 7, 2017]];
        let undetectable = vec![vec![6, 3, 2017], vec![8, 5, 2017], vec![9, 4, 2017]];

        assert_eq!(change_frequency_analysis(&days_first), Some(true));
        assert_eq!(change_frequency_analysis(&months_first), Some(false));
        assert_eq!(change_frequency_analysis(&undetectable), None);
    }

    #[test]
    fn test_order_date_components() {
        assert_eq!(order_date_components("3/4/2011"), (3, 4, 2011));
        assert_eq!(order_date_components("2011/4/3"), (4, 3, 2011));
        assert_eq!(order_date_components("4/2011/3"), (4, 3, 2011));
        assert_eq!(order_date_components("11/3/4"), (3, 4, 2011));
        assert_eq!(order_date_components("03.04.2011"), (3, 4, 2011));
        assert_eq!(order_date_components("03- 04- 2011"), (3, 4, 2011));
    }

    #[test]
    fn test_parse_time_components() {
        assert_eq!(parse_time_components("12:34"), (12, 34, 0));
        assert_eq!(parse_time_components("1:23:45"), (1, 23, 45));
        assert_eq!(parse_time_components("12:34:56"), (12, 34, 56));
        assert_eq!(parse_time_components("01.02.34"), (1, 2, 34));
    }

    #[test]
    fn test_apply_ampm() {
        assert_eq!(apply_ampm(12, "PM"), 12);
        assert_eq!(apply_ampm(12, "AM"), 0);
        assert_eq!(apply_ampm(5, "PM"), 17);
        assert_eq!(apply_ampm(7, "AM"), 7);
        assert_eq!(apply_ampm(1, "PM"), 13);
        assert_eq!(apply_ampm(2, "AM"), 2);
    }

    #[test]
    fn test_normalize_ampm() {
        assert_eq!(normalize_ampm("am"), "AM");
        assert_eq!(normalize_ampm("pm"), "PM");
        assert_eq!(normalize_ampm("AM"), "AM");
        assert_eq!(normalize_ampm("PM"), "PM");
        assert_eq!(normalize_ampm("a.m."), "AM");
        assert_eq!(normalize_ampm("p.m."), "PM");
        assert_eq!(normalize_ampm("A.M."), "AM");
        assert_eq!(normalize_ampm("P.M."), "PM");
    }

    #[test]
    fn test_index_above_value() {
        let array = vec![34, 16];

        assert!(index_above_value(0, 33)(&array));
        assert!(!index_above_value(0, 34)(&array));
        assert!(index_above_value(1, 15)(&array));
        assert!(!index_above_value(1, 16)(&array));
        assert!(!index_above_value(1, 17)(&array));
    }

    #[test]
    fn test_is_negative() {
        assert!(is_negative(-1));
        assert!(is_negative(-15));
        assert!(is_negative(std::i32::MIN));

        assert!(!is_negative(0));
        assert!(!is_negative(1));
        assert!(!is_negative(15));
        assert!(!is_negative(std::i32::MAX));
    }

    #[test]
    fn test_group_array_by_value_at_index() {
        let array = vec![
            vec!["8".to_string(), "30".to_string(), "sample".to_string()],
            vec!["9".to_string(), "50".to_string(), "sample".to_string()],
            vec!["6".to_string(), "30".to_string(), "sample".to_string()],
        ];

        let grouped_by_0 = group_array_by_value_at_index(&array, 0);
        assert_eq!(grouped_by_0.len(), 3);

        let grouped_by_1 = group_array_by_value_at_index(&array, 1);
        assert_eq!(grouped_by_1.len(), 2);

        let grouped_by_2 = group_array_by_value_at_index(&array, 2);
        assert_eq!(grouped_by_2.len(), 1);
    }
}
