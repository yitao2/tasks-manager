//! Asia/Shanghai 业务日历与统计时间窗口。
//!
//! V1 统计窗口最长 365 个上海自然日。该运行窗口内使用 Asia/Shanghai 的 UTC+08:00
//! 民用时间规则；所有外部时间戳仍以 UTC Unix 毫秒表示。时区偏移集中定义，禁止调用
//! Worker、浏览器或 CI runner 的系统本地时区。

/// 公司业务采用的 IANA 时区标识。
pub const BUSINESS_TIME_ZONE: &str = "Asia/Shanghai";
/// V1 统计窗口的默认自然日数。
pub const DEFAULT_WINDOW_DAYS: u16 = 30;
/// V1 统计窗口允许查询的最大自然日数。
pub const MAX_WINDOW_DAYS: u16 = 365;

const MILLIS_PER_DAY: i64 = 86_400_000;
const SHANGHAI_OFFSET_MS: i64 = 8 * 60 * 60 * 1_000;

/// Asia/Shanghai 在当前 V1 统计覆盖范围内相对 UTC 的偏移毫秒数。
///
/// 业务窗口以当前日期为结束日期且最多回溯 365 天，不使用运行环境本地时区。
const BUSINESS_UTC_OFFSET_MS: i64 = SHANGHAI_OFFSET_MS;

/// 上海业务日历中的公历日期。
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct BusinessDate {
    /// 公历年份，范围为 1..=9999。
    pub year: i32,
    /// 月份，范围为 1..=12。
    pub month: u8,
    /// 当月日期，从 1 开始。
    pub day: u8,
}

impl BusinessDate {
    /// 严格解析 YYYY-MM-DD 日期；拒绝时间后缀、空格和不存在的公历日期。
    pub fn parse(value: &str) -> Result<Self, AnalyticsWindowError> {
        let bytes = value.as_bytes();
        if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
            return Err(AnalyticsWindowError::InvalidDate);
        }

        let year = parse_digits(&bytes[0..4]).ok_or(AnalyticsWindowError::InvalidDate)?;
        let month = parse_digits(&bytes[5..7]).ok_or(AnalyticsWindowError::InvalidDate)?;
        let day = parse_digits(&bytes[8..10]).ok_or(AnalyticsWindowError::InvalidDate)?;

        let date = Self {
            year,
            month: u8::try_from(month).map_err(|_| AnalyticsWindowError::InvalidDate)?,
            day: u8::try_from(day).map_err(|_| AnalyticsWindowError::InvalidDate)?,
        };
        if !(1..=9999).contains(&date.year)
            || !(1..=12).contains(&date.month)
            || date.day == 0
            || date.day > days_in_month(date.year, date.month)
        {
            return Err(AnalyticsWindowError::InvalidDate);
        }
        Ok(date)
    }

    /// 将日期按 YYYY-MM-DD 格式序列化。
    pub fn to_iso_string(self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }

    /// 返回该日期相对 1970-01-01 的公历日序号。
    pub fn days_since_epoch(self) -> i64 {
        days_from_civil(self.year, self.month, self.day)
    }

    /// 按公历自然日偏移日期，自动处理月末、闰日和跨年。
    pub fn checked_add_days(self, days: i64) -> Result<Self, AnalyticsWindowError> {
        let target = self
            .days_since_epoch()
            .checked_add(days)
            .ok_or(AnalyticsWindowError::TimestampOutOfRange)?;
        civil_from_days(target).ok_or(AnalyticsWindowError::InvalidDate)
    }

    fn from_days_since_epoch(days: i64) -> Result<Self, AnalyticsWindowError> {
        civil_from_days(days).ok_or(AnalyticsWindowError::InvalidDate)
    }
}

/// 统计日期或时间窗口无效的稳定领域错误。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AnalyticsWindowError {
    /// 日期不是严格有效的 YYYY-MM-DD 公历日期。
    InvalidDate,
    /// 开始日期晚于结束日期，或窗口长度为零。
    InvalidRange,
    /// 查询范围超过 365 个上海自然日。
    WindowTooLarge,
    /// 时间戳换算超出可表示的整数范围。
    TimestampOutOfRange,
}

/// 已转换为 UTC 时间戳的上海业务日期窗口。
///
/// 日期范围的结束日期包含在内；底层时间区间采用 [start_at_ms, end_at_ms_exclusive)。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BusinessWindow {
    /// 包含的第一个上海自然日。
    pub start_date: BusinessDate,
    /// 包含的最后一个上海自然日。
    pub end_date: BusinessDate,
    /// 开始日期上海当地 00:00 对应的 UTC Unix 毫秒。
    pub start_at_ms: i64,
    /// 结束日期下一天上海当地 00:00 对应的 UTC Unix 毫秒（不包含）。
    pub end_at_ms_exclusive: i64,
    /// 窗口包含的上海自然日数量。
    pub span_days: u16,
}

impl BusinessWindow {
    /// 根据包含起止日期的用户输入创建窗口。
    pub fn from_inclusive_dates(
        start_date: BusinessDate,
        end_date: BusinessDate,
    ) -> Result<Self, AnalyticsWindowError> {
        let start_day = start_date.days_since_epoch();
        let end_day = end_date.days_since_epoch();
        let span = end_day
            .checked_sub(start_day)
            .and_then(|value| value.checked_add(1))
            .ok_or(AnalyticsWindowError::TimestampOutOfRange)?;

        if span <= 0 {
            return Err(AnalyticsWindowError::InvalidRange);
        }
        if span > i64::from(MAX_WINDOW_DAYS) {
            return Err(AnalyticsWindowError::WindowTooLarge);
        }

        let end_exclusive_day = end_day
            .checked_add(1)
            .ok_or(AnalyticsWindowError::TimestampOutOfRange)?;
        let start_at_ms = local_midnight_to_utc_ms(start_day)?;
        let end_at_ms_exclusive = local_midnight_to_utc_ms(end_exclusive_day)?;

        Ok(Self {
            start_date,
            end_date,
            start_at_ms,
            end_at_ms_exclusive,
            span_days: u16::try_from(span)
                .map_err(|_| AnalyticsWindowError::TimestampOutOfRange)?,
        })
    }

    /// 根据固定 UTC 时钟生成最近 N 个上海自然日，包含当前业务日期。
    pub fn trailing_days(now_utc_ms: i64, days: u16) -> Result<Self, AnalyticsWindowError> {
        if days == 0 {
            return Err(AnalyticsWindowError::InvalidRange);
        }
        if days > MAX_WINDOW_DAYS {
            return Err(AnalyticsWindowError::WindowTooLarge);
        }

        let local_now = now_utc_ms
            .checked_add(BUSINESS_UTC_OFFSET_MS)
            .ok_or(AnalyticsWindowError::TimestampOutOfRange)?;
        let current_day = local_now.div_euclid(MILLIS_PER_DAY);
        let end_date = BusinessDate::from_days_since_epoch(current_day)?;
        let start_date = end_date.checked_add_days(-(i64::from(days) - 1))?;

        Self::from_inclusive_dates(start_date, end_date)
    }
}

fn local_midnight_to_utc_ms(local_day: i64) -> Result<i64, AnalyticsWindowError> {
    local_day
        .checked_mul(MILLIS_PER_DAY)
        .and_then(|value| value.checked_sub(BUSINESS_UTC_OFFSET_MS))
        .ok_or(AnalyticsWindowError::TimestampOutOfRange)
}

fn parse_digits(bytes: &[u8]) -> Option<i32> {
    bytes.iter().try_fold(0_i32, |value, byte| {
        if !byte.is_ascii_digit() {
            return None;
        }
        value.checked_mul(10)?.checked_add(i32::from(*byte - b'0'))
    })
}

fn is_leap_year(year: i32) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 0,
    }
}

/// Howard Hinnant 的公历日序号算法；结果以 1970-01-01 为 0。
fn days_from_civil(year: i32, month: u8, day: u8) -> i64 {
    let mut year = i64::from(year);
    let month = i64::from(month);
    year -= i64::from(month <= 2);
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let year_of_era = year - era * 400;
    let shifted_month = month + if month > 2 { -3 } else { 9 };
    let day_of_year = (153 * shifted_month + 2) / 5 + i64::from(day) - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// 将 Unix 日序号还原为公历日期。
fn civil_from_days(days: i64) -> Option<BusinessDate> {
    let shifted_days = days.checked_add(719_468)?;
    let era = if shifted_days >= 0 {
        shifted_days
    } else {
        shifted_days - 146_096
    } / 146_097;
    let day_of_era = shifted_days - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_parameter = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_parameter + 2) / 5 + 1;
    let month = month_parameter + if month_parameter < 10 { 3 } else { -9 };
    year += i64::from(month <= 2);

    if !(1..=9999).contains(&year) {
        return None;
    }

    Some(BusinessDate {
        year: i32::try_from(year).ok()?,
        month: u8::try_from(month).ok()?,
        day: u8::try_from(day).ok()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_only_real_iso_calendar_dates() {
        assert_eq!(
            BusinessDate::parse("2024-02-29"),
            Ok(BusinessDate {
                year: 2024,
                month: 2,
                day: 29,
            })
        );
        for invalid in [
            "2025-02-29",
            "2026-13-01",
            "2026-04-31",
            "2026-1-01",
            "2026-01-01T00:00:00Z",
            " 2026-01-01",
        ] {
            assert_eq!(
                BusinessDate::parse(invalid),
                Err(AnalyticsWindowError::InvalidDate),
                "{invalid}"
            );
        }
    }

    #[test]
    fn date_arithmetic_handles_leap_days_months_and_years() {
        let february_28 = BusinessDate::parse("2024-02-28").expect("valid date");
        let march_1 = february_28
            .checked_add_days(2)
            .expect("date arithmetic should succeed");
        assert_eq!(march_1.to_iso_string(), "2024-03-01");

        let year_end = BusinessDate::parse("2025-12-31").expect("valid date");
        assert_eq!(
            year_end.checked_add_days(1).expect("next year"),
            BusinessDate::parse("2026-01-01").expect("valid date")
        );
    }

    #[test]
    fn default_window_is_the_last_thirty_shanghai_calendar_days() {
        let window = BusinessWindow::trailing_days(1_798_128_000_000, DEFAULT_WINDOW_DAYS)
            .expect("fixed clock is valid");

        assert_eq!(window.start_date.to_iso_string(), "2026-11-26");
        assert_eq!(window.end_date.to_iso_string(), "2026-12-25");
        assert_eq!(window.span_days, 30);
        assert_eq!(window.start_at_ms, 1_795_622_400_000);
        assert_eq!(window.end_at_ms_exclusive, 1_798_214_400_000);
    }

    #[test]
    fn local_midnight_boundary_uses_the_shanghai_business_date() {
        let midnight_utc = 1_798_128_000_000;
        let before =
            BusinessWindow::trailing_days(midnight_utc - 1, 1).expect("instant before midnight");
        let at = BusinessWindow::trailing_days(midnight_utc, 1).expect("instant at midnight");
        let after =
            BusinessWindow::trailing_days(midnight_utc + 1, 1).expect("instant after midnight");

        assert_eq!(before.end_date.to_iso_string(), "2026-12-24");
        assert_eq!(at.end_date.to_iso_string(), "2026-12-25");
        assert_eq!(after.end_date.to_iso_string(), "2026-12-25");
    }

    #[test]
    fn inclusive_dates_become_a_half_open_utc_interval() {
        let window = BusinessWindow::from_inclusive_dates(
            BusinessDate::parse("2026-12-25").expect("valid start"),
            BusinessDate::parse("2026-12-25").expect("valid end"),
        )
        .expect("single-day window");

        assert_eq!(window.span_days, 1);
        assert_eq!(window.start_at_ms, 1_798_128_000_000);
        assert_eq!(window.end_at_ms_exclusive, 1_798_214_400_000);
        assert_eq!(
            window.end_at_ms_exclusive - window.start_at_ms,
            MILLIS_PER_DAY
        );
    }

    #[test]
    fn max_window_is_accepted_and_366_days_are_rejected() {
        let max_window = BusinessWindow::from_inclusive_dates(
            BusinessDate::parse("2025-12-26").expect("valid start"),
            BusinessDate::parse("2026-12-25").expect("valid end"),
        )
        .expect("365-day window is accepted");
        assert_eq!(max_window.span_days, MAX_WINDOW_DAYS);

        assert_eq!(
            BusinessWindow::from_inclusive_dates(
                BusinessDate::parse("2025-12-25").expect("valid start"),
                BusinessDate::parse("2026-12-25").expect("valid end"),
            ),
            Err(AnalyticsWindowError::WindowTooLarge)
        );
    }

    #[test]
    fn reversed_and_empty_windows_are_rejected() {
        let start = BusinessDate::parse("2026-12-26").expect("valid start");
        let end = BusinessDate::parse("2026-12-25").expect("valid end");
        assert_eq!(
            BusinessWindow::from_inclusive_dates(start, end),
            Err(AnalyticsWindowError::InvalidRange)
        );
        assert_eq!(
            BusinessWindow::trailing_days(1_798_128_000_000, 0),
            Err(AnalyticsWindowError::InvalidRange)
        );
    }
}
