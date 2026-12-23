use chrono::{Datelike, Duration, NaiveDate};
const MONTHS: [&str; 12] = ["Farvardin","Ordibehesht","Khordad","Tir","Mordad","Shahrivar","Mehr","Aban","Azar","Dey","Bahman","Esfand"];
pub fn jalali(date: NaiveDate) -> (i32, u32, u32) {
    let (gy, gm, gd) = (date.year() as i64, date.month() as usize, date.day() as i64);
    let before = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
    let y2 = if gm > 2 { gy + 1 } else { gy };
    let mut d = 355666 + 365 * gy + (y2 + 3) / 4 - (y2 + 99) / 100 + (y2 + 399) / 400 + gd + before[gm - 1];
    let mut y = -1595 + 33 * (d / 12053); d %= 12053;
    y += 4 * (d / 1461); d %= 1461;
    if d > 365 { y += (d - 1) / 365; d = (d - 1) % 365; }
    let (m, day) = if d < 186 { (1 + d / 31, 1 + d % 31) } else { (7 + (d - 186) / 30, 1 + (d - 186) % 30) };
    (y as i32, m as u32, day as u32)
}
pub fn format(d: NaiveDate) -> String {
    let (y, m, day) = jalali(d);
    format!("{day} {} {y}", MONTHS[m as usize - 1])
}
/// Parses a Jalali date written as YYYY-MM-DD.
pub fn parse(s: &str) -> Option<NaiveDate> {
    let v: Vec<i32> = s.trim().split(['-', '/']).map(|x| x.parse().ok()).collect::<Option<_>>()?;
    let [y, m, d] = v[..] else { return None };
    if !(1200..1700).contains(&y) || !(1..=12).contains(&m) || !(1..=31).contains(&d) { return None; }
    let mut date = NaiveDate::from_ymd_opt(y + 621, 3, 19)?;
    while jalali(date) < (y, 1, 1) { date += Duration::days(1); }
    date += Duration::days(if m <= 6 { (m - 1) * 31 } else { 186 + (m - 7) * 30 } as i64 + d as i64 - 1);
    (jalali(date) == (y, m as u32, d as u32)).then_some(date)
}
/// First and last day of the previous Jalali month.
pub fn last_month(today: NaiveDate) -> (NaiveDate, NaiveDate) {
    let end = today - Duration::days(jalali(today).2 as i64);
    (end - Duration::days(jalali(end).2 as i64 - 1), end)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn jalali_round_trip() {
        let d = NaiveDate::from_ymd_opt(2026, 12, 23).unwrap();
        assert_eq!(jalali(d), (1405, 10, 2));
        assert_eq!(parse("1405-10-02"), Some(d));
        assert_eq!(parse("1405-12-30"), None);
    }
}
