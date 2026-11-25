//! 本地时间的纯换算：`HH:MM` 解析、跨夜时段判定、时刻对齐与日期读取。
//! 所有函数只接收调用方传入的毫秒时间戳，模块内不读取系统时钟，也不依赖 tauri。
//! 时间点一律按本地时区解释。

use chrono::{DateTime, Datelike, Local, TimeZone, Timelike};

/// 一天的分钟数。
pub const MINUTES_PER_DAY: u32 = 1440;

/// 一天的毫秒数。
pub const DAY_MS: i64 = 86_400_000;

/// 把毫秒时间戳转成本地时间。
///
/// - 参数 `now_ms`：调用方给定的毫秒时间戳，按本地时区解释。
/// - 返回值：可解析时为本地时间；时间戳越界或处于夏令时歧义点时返回 `None`。
fn local_datetime(now_ms: i64) -> Option<DateTime<Local>> {
    Local.timestamp_millis_opt(now_ms).single()
}

/// 把 `HH:MM` 解析成当日分钟数；非法（非两位/越界）返回 None。
///
/// - 参数 `text`：形如 `09:30` 的时刻字符串，长度必须恰为 5。
/// - 返回值：合法时为 0 到 1439 的分钟数；格式不符或时分越界时为 `None`。
pub fn parse_hhmm(text: &str) -> Option<u32> {
    let bytes = text.as_bytes();
    if bytes.len() != 5 || bytes[2] != b':' {
        return None;
    }
    let hour = parse_two_digits(&bytes[0..2])?;
    let minute = parse_two_digits(&bytes[3..5])?;
    if hour >= 24 || minute >= 60 {
        return None;
    }
    Some(hour * 60 + minute)
}

/// 把两位十进制数字解析成数值；非数字返回 `None`。
///
/// - 参数 `digits`：恰好两个字节的切片。
/// - 返回值：解析出的数值，全部为 ASCII 数字时才有值。
fn parse_two_digits(digits: &[u8]) -> Option<u32> {
    let mut value = 0_u32;
    for byte in digits {
        if !byte.is_ascii_digit() {
            return None;
        }
        value = value * 10 + u32::from(byte - b'0');
    }
    Some(value)
}

/// 本地时间下的当日分钟数。
///
/// - 参数 `now_ms`：调用方给定的毫秒时间戳。
/// - 返回值：当日已过的分钟数，范围 0 到 1439；时间戳不可解析时返回 0。
pub fn minutes_of(now_ms: i64) -> u32 {
    match local_datetime(now_ms) {
        Some(moment) => moment.hour() * 60 + moment.minute(),
        None => 0,
    }
}

/// 判断分钟数是否落在 `from–to` 区间；起止相同或任一非法视为无时段，返回 false；支持跨夜。
///
/// - 参数 `from`：时段起点 `HH:MM`，包含该分钟。
/// - 参数 `to`：时段终点 `HH:MM`，不包含该分钟；小于 `from` 时表示跨夜。
/// - 参数 `minutes`：待判断的当日分钟数。
/// - 返回值：落在时段内为 `true`，否则为 `false`。
pub fn in_window(from: &str, to: &str, minutes: u32) -> bool {
    let (Some(start), Some(end)) = (parse_hhmm(from), parse_hhmm(to)) else {
        return false;
    };
    if start == end || minutes >= MINUTES_PER_DAY {
        return false;
    }
    if start < end {
        minutes >= start && minutes < end
    } else {
        minutes >= start || minutes < end
    }
}

/// 把 `HH:MM` 对齐到不早于 `now_ms` 的当天时刻或次日同时刻（已过则顺延一天）；非法时间点返回 None。
///
/// - 参数 `now_ms`：判定基准的毫秒时间戳。
/// - 参数 `hhmm`：目标时刻 `HH:MM`。
/// - 返回值：对齐后的毫秒时间戳；时刻非法或本地时间无法构造时为 `None`。
pub fn next_daily_at(now_ms: i64, hhmm: &str) -> Option<i64> {
    let minutes = parse_hhmm(hhmm)?;
    let now = local_datetime(now_ms)?;
    let (hour, minute) = (minutes / 60, minutes % 60);
    let today = now.date_naive();
    if let Some(candidate) = local_ms_at(today, hour, minute) {
        if candidate >= now_ms {
            return Some(candidate);
        }
    }
    local_ms_at(today.succ_opt()?, hour, minute)
}

/// 把某个本地日期加上时分后换成毫秒时间戳。
///
/// - 参数 `date`：本地日期。
/// - 参数 `hour`：0 到 23 的小时。
/// - 参数 `minute`：0 到 59 的分钟。
/// - 返回值：该本地时刻的毫秒时间戳；时分非法或落入夏令时空档时为 `None`。
fn local_ms_at(date: chrono::NaiveDate, hour: u32, minute: u32) -> Option<i64> {
    let naive = date.and_hms_opt(hour, minute, 0)?;
    Local
        .from_local_datetime(&naive)
        .single()
        .map(|moment| moment.timestamp_millis())
}

/// 把时刻对齐到提醒时段的下一段起点：今天该时刻未到就用今天，否则用明天；非法返回 None。
///
/// - 参数 `now_ms`：判定基准的毫秒时间戳。
/// - 参数 `from`：时段起点的 `HH:MM`。
/// - 返回值：下一段起点的毫秒时间戳；时刻非法时为 `None`。
pub fn next_window_start(now_ms: i64, from: &str) -> Option<i64> {
    next_daily_at(now_ms, from)
}

/// 本地日期与星期，供今日任务标题与测试断言使用；返回 `(年, 月, 日, 星期 1=周一..7=周日)`。
///
/// - 参数 `now_ms`：调用方给定的毫秒时间戳。
/// - 返回值：年月日与星期序号；时间戳不可解析时回退到 1970-01-01 星期四。
pub fn local_date(now_ms: i64) -> (i32, u32, u32, u32) {
    match local_datetime(now_ms) {
        Some(moment) => (
            moment.year(),
            moment.month(),
            moment.day(),
            moment.weekday().number_from_monday(),
        ),
        None => (1970, 1, 1, 4),
    }
}
