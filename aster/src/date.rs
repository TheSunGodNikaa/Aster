#![allow(dead_code)] // Shared date helpers are adopted by screens throughout Phase A.

#[cfg(not(windows))]
use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(windows)]
pub(crate) fn local_date() -> (i32, u32, u32) {
    #[repr(C)]
    struct SystemTime {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milliseconds: u16,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetLocalTime(system_time: *mut SystemTime);
    }
    let mut now = SystemTime {
        year: 0,
        month: 0,
        day_of_week: 0,
        day: 0,
        hour: 0,
        minute: 0,
        second: 0,
        milliseconds: 0,
    };
    // SAFETY: GetLocalTime writes one SYSTEMTIME value to this valid pointer.
    unsafe { GetLocalTime(&mut now) };
    (
        i32::from(now.year),
        u32::from(now.month),
        u32::from(now.day),
    )
}

pub(crate) fn is_leap_year(year: i32) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

pub(crate) fn days_in_month(year: i32, month: u32) -> Option<u32> {
    Some(match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => return None,
    })
}

pub(crate) fn parse_iso(value: &str) -> Option<(i32, u32, u32)> {
    let bytes = value.as_bytes();
    if bytes.len() != 10
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || !bytes[..4].iter().all(u8::is_ascii_digit)
        || !bytes[5..7].iter().all(u8::is_ascii_digit)
        || !bytes[8..].iter().all(u8::is_ascii_digit)
    {
        return None;
    }
    let year = value[..4].parse::<i32>().ok()?;
    let month = value[5..7].parse::<u32>().ok()?;
    let day = value[8..].parse::<u32>().ok()?;
    valid_ymd(year, month, day).then_some((year, month, day))
}

pub(crate) fn parse_dmy(value: &str) -> Option<(i32, u32, u32)> {
    let bytes = value.as_bytes();
    if bytes.len() != 10
        || bytes[2] != b'/'
        || bytes[5] != b'/'
        || !bytes[..2].iter().all(u8::is_ascii_digit)
        || !bytes[3..5].iter().all(u8::is_ascii_digit)
        || !bytes[6..].iter().all(u8::is_ascii_digit)
    {
        return None;
    }
    let day = value[..2].parse::<u32>().ok()?;
    let month = value[3..5].parse::<u32>().ok()?;
    let year = value[6..].parse::<i32>().ok()?;
    valid_ymd(year, month, day).then_some((year, month, day))
}

pub(crate) fn parse_dmy_flexible(value: &str) -> Option<(i32, u32, u32)> {
    let cleaned = value.trim().replace(['-', '.'], "/");
    let mut parts = cleaned.split('/');
    let day = parts.next()?.trim().parse::<u32>().ok()?;
    let month = parts.next()?.trim().parse::<u32>().ok()?;
    let year = parts.next()?.trim().parse::<i32>().ok()?;
    if parts.next().is_some() || !(1900..=2200).contains(&year) {
        return None;
    }
    valid_ymd(year, month, day).then_some((year, month, day))
}

pub(crate) fn parse_dmy_or_iso(value: &str) -> Option<(i32, u32, u32)> {
    parse_dmy(value).or_else(|| parse_iso(value))
}

pub(crate) fn in_financial_year(value: &str, start_year: i32) -> bool {
    parse_iso(value).is_some_and(|(year, month, _)| {
        if month >= 4 {
            year == start_year
        } else {
            year.checked_sub(1) == Some(start_year)
        }
    })
}

pub(crate) fn financial_year_bounds(start_year: i32) -> (String, String) {
    (
        format_iso((start_year, 4, 1)),
        format_iso((start_year + 1, 3, 31)),
    )
}

pub(crate) fn format_iso((year, month, day): (i32, u32, u32)) -> String {
    format!("{year:04}-{month:02}-{day:02}")
}

pub(crate) fn format_dmy((year, month, day): (i32, u32, u32)) -> String {
    format!("{day:02}/{month:02}/{year:04}")
}

pub(crate) fn iso_to_dmy(value: &str) -> Option<String> {
    parse_iso(value).map(format_dmy)
}

pub(crate) fn dmy_to_iso(value: &str) -> Option<String> {
    parse_dmy(value).map(format_iso)
}

pub(crate) fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = (if y >= 0 { y } else { y - 399 }) / 400;
    let yoe = y - era * 400;
    let mp = (month + 9).rem_euclid(12);
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

pub(crate) fn weekday_monday_first(year: i32, month: u32, day: u32) -> usize {
    (days_from_civil(i64::from(year), i64::from(month), i64::from(day)) + 3).rem_euclid(7) as usize
}

pub(crate) fn ist_date() -> (i32, u32, u32) {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
        + 19_800;
    civil_from_days(seconds.div_euclid(86_400))
}

fn valid_ymd(year: i32, month: u32, day: u32) -> bool {
    (1..=9999).contains(&year)
        && days_in_month(year, month).is_some_and(|last_day| (1..=last_day).contains(&day))
}

#[cfg(not(windows))]
pub(crate) fn local_date() -> (i32, u32, u32) {
    let days = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        / 86_400;
    civil_from_days(days as i64)
}

pub(crate) fn civil_from_days(days_since_epoch: i64) -> (i32, u32, u32) {
    let z = days_since_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = month_prime + if month_prime < 10 { 3 } else { -9 };
    year += i64::from(month <= 2);
    (year as i32, month as u32, day as u32)
}

#[cfg(test)]
mod tests {
    use super::{civil_from_days, days_from_civil, format_dmy, format_iso, parse_dmy, parse_iso};

    #[test]
    fn indian_and_iso_formats_round_trip() {
        let date = (2024, 2, 29);
        assert_eq!(parse_dmy(&format_dmy(date)), Some(date));
        assert_eq!(parse_iso(&format_iso(date)), Some(date));
    }

    #[test]
    fn invalid_calendar_dates_are_rejected() {
        assert_eq!(parse_dmy("29/02/2023"), None);
        assert_eq!(parse_iso("2024-13-01"), None);
    }

    #[test]
    fn civil_days_round_trip() {
        for (y, m, d) in [
            (1970, 1, 1),
            (2024, 2, 29),
            (2026, 11, 30),
            (2026, 12, 31),
            (2027, 3, 31),
        ] {
            let n = days_from_civil(y.into(), m.into(), d.into());
            assert_eq!(civil_from_days(n), (y, m as u32, d as u32));
        }
    }
}
