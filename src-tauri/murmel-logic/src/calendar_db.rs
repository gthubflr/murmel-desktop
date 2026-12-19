//! Termine durchsuchen (Desktop, Thunderbird): Suche, einfache Wiederholungen, Vorlesetext.
//!
//! Alle Zeiten sind Unix-Sekunden (UTC). Die Ortszeit kommt als Funktion `offset(utc) -> Sekunden`.

/// Ein Termin so, wie ihn die Datenbank liefert.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalEvent {
    pub title: String,
    pub location: String,
    pub description: String,
    pub start: i64,
    pub all_day: bool,
    /// Wiederholungsregel, z. B. `FREQ=WEEKLY;BYDAY=MO` (ohne `RRULE:`).
    pub rrule: Option<String>,
    /// Ausgenommene Beginne (Unix-Sekunden).
    pub exdates: Vec<i64>,
}

/// Ein Treffer: ein einzelner Termin mit seinem Beginn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub start: i64,
    pub title: String,
    pub location: String,
    pub all_day: bool,
}

const DAY: i64 = 86_400;

/// Tage seit 1970-01-01 -> (Jahr, Monat 1..=12, Tag).
fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// (Jahr, Monat, Tag) -> Tage seit 1970-01-01.
pub fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = if m > 2 { m - 3 } else { m + 9 } as i64;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn month_days(y: i64, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ => {
            if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 {
                29
            } else {
                28
            }
        }
    }
}

/// 0 = Montag … 6 = Sonntag.
fn weekday(days: i64) -> u32 {
    (days + 3).rem_euclid(7) as u32
}

const WEEKDAYS: [&str; 7] = ["Montag", "Dienstag", "Mittwoch", "Donnerstag", "Freitag", "Samstag", "Sonntag"];
const MONTHS: [&str; 12] = [
    "Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November",
    "Dezember",
];

struct Rule {
    freq: String,
    interval: i64,
    count: Option<usize>,
    until: Option<i64>,
    by_day: Vec<u32>,
}

/// „20261231T235959Z“ oder „20261231“ -> Unix-Sekunden (UTC).
fn parse_ical_time(text: &str) -> Option<i64> {
    let digits: String = text.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.len() < 8 {
        return None;
    }
    let num = |a: usize, b: usize| digits.get(a..b).and_then(|s| s.parse::<i64>().ok());
    let days = days_from_civil(num(0, 4)?, num(4, 6)? as u32, num(6, 8)? as u32);
    let secs = if digits.len() >= 14 { num(8, 10)? * 3600 + num(10, 12)? * 60 + num(12, 14)? } else { 0 };
    Some(days * DAY + secs)
}

fn parse_rule(text: &str) -> Option<Rule> {
    let mut rule = Rule { freq: String::new(), interval: 1, count: None, until: None, by_day: Vec::new() };
    for part in text.trim_start_matches("RRULE:").split(';') {
        let (key, value) = part.split_once('=')?;
        match key {
            "FREQ" => rule.freq = value.to_string(),
            "INTERVAL" => rule.interval = value.parse::<i64>().ok()?.max(1),
            "COUNT" => rule.count = value.parse().ok(),
            "UNTIL" => rule.until = parse_ical_time(value),
            "BYDAY" => {
                for d in value.split(',') {
                    let name = d.trim_start_matches(|c: char| c.is_ascii_digit() || c == '+' || c == '-');
                    rule.by_day.push(match name {
                        "MO" => 0,
                        "TU" => 1,
                        "WE" => 2,
                        "TH" => 3,
                        "FR" => 4,
                        "SA" => 5,
                        "SU" => 6,
                        _ => continue,
                    });
                }
            }
            _ => {}
        }
    }
    matches!(rule.freq.as_str(), "DAILY" | "WEEKLY" | "MONTHLY" | "YEARLY").then_some(rule)
}

/// Beginne des Termins zwischen `from` und `to` (beide Grenzen eingeschlossen). Wiederholungen:
/// täglich, wöchentlich (mit BYDAY), monatlich (gleicher Tag) und jährlich, mit INTERVAL, COUNT und
/// UNTIL; ausgenommene Tage (EXDATE) fallen weg. Andere Regeln gelten als einzelner Termin.
pub fn occurrences(event: &CalEvent, from: i64, to: i64, offset: &dyn Fn(i64) -> i64) -> Vec<i64> {
    let rule = event.rrule.as_deref().and_then(parse_rule);
    let Some(rule) = rule else {
        return if event.start >= from && event.start <= to { vec![event.start] } else { Vec::new() };
    };
    let local = |utc: i64| utc + if event.all_day { 0 } else { offset(utc) };
    let to_utc = |local_secs: i64| {
        if event.all_day {
            return local_secs;
        }
        let guess = local_secs - offset(local_secs);
        local_secs - offset(guess)
    };
    let start_local = local(event.start);
    let start_day = start_local.div_euclid(DAY);
    let time_of_day = start_local.rem_euclid(DAY);
    let (sy, sm, sd) = civil(start_day);
    let mut found = Vec::new();
    let mut emitted = 0usize;
    let mut push = |day: i64, found: &mut Vec<i64>, emitted: &mut usize| -> bool {
        let utc = to_utc(day * DAY + time_of_day);
        if utc < event.start {
            return true;
        }
        if rule.until.is_some_and(|u| utc > u) {
            return false;
        }
        *emitted += 1;
        if rule.count.is_some_and(|c| *emitted > c) {
            return false;
        }
        if utc > to {
            return false;
        }
        if utc >= from && !event.exdates.contains(&utc) {
            found.push(utc);
        }
        true
    };
    for k in 0..5000i64 {
        let n = k * rule.interval;
        let keep_going = match rule.freq.as_str() {
            "DAILY" => push(start_day + n, &mut found, &mut emitted),
            "WEEKLY" => {
                let week_start = start_day - weekday(start_day) as i64 + 7 * n;
                let mut days: Vec<u32> =
                    if rule.by_day.is_empty() { vec![weekday(start_day)] } else { rule.by_day.clone() };
                days.sort_unstable();
                days.iter().all(|d| push(week_start + *d as i64, &mut found, &mut emitted))
            }
            "MONTHLY" => {
                let total = sy * 12 + (sm as i64 - 1) + n;
                let (y, m) = (total.div_euclid(12), (total.rem_euclid(12) + 1) as u32);
                if sd <= month_days(y, m) { push(days_from_civil(y, m, sd), &mut found, &mut emitted) } else { true }
            }
            _ => {
                let y = sy + n;
                if sd <= month_days(y, sm) { push(days_from_civil(y, sm, sd), &mut found, &mut emitted) } else { true }
            }
        };
        if !keep_going {
            break;
        }
    }
    found
}

/// Beginn eines gesprochenen Termins in Ortszeit-Sekunden (wie auf Android: ohne Tag heute oder, wenn
/// die Zeit vorbei ist, morgen; Wochentag = der nächste solche Tag; Datum = das nächste Mal).
pub fn resolve_start(date: crate::calendar::DateSpec, hour: u8, minute: u8, now_local: i64) -> i64 {
    use crate::calendar::DateSpec;
    let today = now_local.div_euclid(DAY);
    let time = hour as i64 * 3600 + minute as i64 * 60;
    let at = |day: i64| day * DAY + time;
    let day = match date {
        DateSpec::None => today + i64::from(at(today) < now_local),
        DateSpec::Today => today,
        DateSpec::Tomorrow => today + 1,
        DateSpec::DayAfterTomorrow => today + 2,
        DateSpec::Weekday(wanted) => {
            let current = (weekday(today) + 1) % 7 + 1; // 1 = Sonntag … 7 = Samstag
            let mut diff = (wanted as i64 - current as i64 + 7) % 7;
            if diff == 0 && at(today) < now_local {
                diff = 7;
            }
            today + diff
        }
        DateSpec::Date { day, month } => {
            let (year, _, _) = civil(today);
            let this_year = days_from_civil(year, month as u32, day as u32);
            if at(this_year) < now_local { days_from_civil(year + 1, month as u32, day as u32) } else { this_year }
        }
    };
    at(day)
}

fn fold(text: &str) -> String {
    text.to_lowercase()
        .replace('ä', "ae")
        .replace('ö', "oe")
        .replace('ü', "ue")
        .replace('ß', "ss")
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Treffer in Titel, Ort oder Beschreibung von `now` − 30 Tage bis + 365 Tage. Kommende zuerst
/// (nach Beginn), danach die vergangenen (jüngste zuerst); höchstens 50.
pub fn search(events: &[CalEvent], query: &str, now: i64, offset: &dyn Fn(i64) -> i64) -> Vec<Hit> {
    let needle = fold(query);
    if needle.is_empty() {
        return Vec::new();
    }
    let (from, to) = (now - 30 * DAY, now + 365 * DAY);
    let mut hits = Vec::new();
    for event in events {
        if !fold(&format!("{} {} {}", event.title, event.location, event.description)).contains(&needle) {
            continue;
        }
        for start in occurrences(event, from, to, offset) {
            hits.push(Hit {
                start,
                title: if event.title.trim().is_empty() { "Ohne Titel".into() } else { event.title.clone() },
                location: event.location.clone(),
                all_day: event.all_day,
            });
        }
    }
    let (mut upcoming, mut past): (Vec<Hit>, Vec<Hit>) = hits.into_iter().partition(|h| h.start >= now - DAY / 2);
    upcoming.sort_by_key(|h| h.start);
    past.sort_by_key(|h| std::cmp::Reverse(h.start));
    upcoming.extend(past);
    upcoming.truncate(50);
    upcoming
}

/// „Zahnarzt, Montag, 12. Mai, 15:00 Uhr“ (ganztägig ohne Uhrzeit).
pub fn describe_hit(hit: &Hit, offset: &dyn Fn(i64) -> i64) -> String {
    let local = hit.start + if hit.all_day { 0 } else { offset(hit.start) };
    let day = local.div_euclid(DAY);
    let (_, month, date) = civil(day);
    let secs = local.rem_euclid(DAY);
    let mut text = format!("{}, {}, {}. {}", hit.title, WEEKDAYS[weekday(day) as usize], date, MONTHS[month as usize - 1]);
    if !hit.all_day {
        text.push_str(&format!(", {}:{:02} Uhr", secs / 3600, secs % 3600 / 60));
    }
    if !hit.location.trim().is_empty() {
        text.push_str(&format!(", {}", hit.location.trim()));
    }
    text
}

/// Vorlesetext: höchstens `limit` Treffer (0 = alle), dann „und noch N weitere“; ohne Treffer
/// „Nichts gefunden“.
pub fn spoken(hits: &[Hit], limit: usize, offset: &dyn Fn(i64) -> i64) -> String {
    if hits.is_empty() {
        return "Nichts gefunden".into();
    }
    let take = if limit == 0 { hits.len() } else { limit.min(hits.len()) };
    let mut parts: Vec<String> = hits.iter().take(take).map(|h| describe_hit(h, offset)).collect();
    if hits.len() > take {
        parts.push(format!("und noch {} weitere", hits.len() - take));
    }
    parts.join(". ")
}

/// Die Termine eines Tages (Ortszeit-Tag `day_start_local`, Mitternacht in Sekunden), nach Beginn.
pub fn day_hits(events: &[CalEvent], day_start_local: i64, offset: &dyn Fn(i64) -> i64) -> Vec<Hit> {
    let guess = day_start_local - offset(day_start_local);
    let from = day_start_local - offset(guess);
    let to = from + DAY - 1;
    let mut hits = Vec::new();
    for event in events {
        for start in occurrences(event, from, to, offset) {
            hits.push(Hit {
                start,
                title: if event.title.trim().is_empty() { "Ohne Titel".into() } else { event.title.clone() },
                location: event.location.clone(),
                all_day: event.all_day,
            });
        }
        // Ganztägige Termine liegen als „floating“-Mitternacht im selben Ortszeit-Tag.
        if event.all_day && event.rrule.is_none() && event.start >= day_start_local && event.start < day_start_local + DAY {
            if !hits.iter().any(|h| h.start == event.start && h.title == event.title) {
                hits.push(Hit { start: event.start, title: event.title.clone(), location: event.location.clone(), all_day: true });
            }
        }
    }
    hits.sort_by_key(|h| h.start);
    hits
}

/// Antwort auf „Welche Termine habe ich …“: „Montag, 21. Dezember: Zahnarzt um 15 Uhr, …“.
pub fn day_text(hits: &[Hit], day_start_local: i64, limit: usize, offset: &dyn Fn(i64) -> i64) -> String {
    let day = day_start_local.div_euclid(DAY);
    let (_, month, date) = civil(day);
    let heading = format!("{}, {}. {}", WEEKDAYS[weekday(day) as usize], date, MONTHS[month as usize - 1]);
    if hits.is_empty() {
        return format!("{heading}: keine Termine");
    }
    let take = if limit == 0 { hits.len() } else { limit.min(hits.len()) };
    let mut parts: Vec<String> = hits
        .iter()
        .take(take)
        .map(|h| {
            if h.all_day {
                format!("{} ganztägig", h.title)
            } else {
                let secs = (h.start + offset(h.start)).rem_euclid(DAY);
                format!("{} um {}:{:02} Uhr", h.title, secs / 3600, secs % 3600 / 60)
            }
        })
        .collect();
    if hits.len() > take {
        parts.push(format!("und noch {} weitere", hits.len() - take));
    }
    format!("{heading}: {}", parts.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utc(_: i64) -> i64 {
        0
    }
    fn at(y: i64, m: u32, d: u32, h: i64) -> i64 {
        days_from_civil(y, m, d) * DAY + h * 3600
    }
    fn ev(title: &str, start: i64, rule: Option<&str>) -> CalEvent {
        CalEvent {
            title: title.into(),
            location: String::new(),
            description: String::new(),
            start,
            all_day: false,
            rrule: rule.map(String::from),
            exdates: Vec::new(),
        }
    }

    #[test]
    fn civil_dates_roundtrip() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(civil(days_from_civil(2026, 12, 19)), (2026, 12, 19));
        assert_eq!(weekday(days_from_civil(2026, 12, 19)), 5); // Samstag
    }

    #[test]
    fn single_event_in_window_only() {
        let e = ev("Zahnarzt", at(2026, 12, 20, 10), None);
        assert_eq!(occurrences(&e, at(2026, 12, 1, 0), at(2026, 12, 31, 0), &utc).len(), 1);
        assert!(occurrences(&e, at(2027, 1, 1, 0), at(2027, 2, 1, 0), &utc).is_empty());
    }

    #[test]
    fn weekly_with_byday_count_and_exdate() {
        let mut e = ev("Sport", at(2026, 12, 7, 18), Some("FREQ=WEEKLY;BYDAY=MO,WE;COUNT=4"));
        let all = occurrences(&e, at(2026, 12, 1, 0), at(2027, 6, 1, 0), &utc);
        assert_eq!(all, vec![at(2026, 12, 7, 18), at(2026, 12, 9, 18), at(2026, 12, 14, 18), at(2026, 12, 16, 18)]);
        e.exdates.push(at(2026, 12, 9, 18));
        assert_eq!(occurrences(&e, at(2026, 12, 1, 0), at(2027, 6, 1, 0), &utc).len(), 3);
    }

    #[test]
    fn daily_interval_until_and_monthly_yearly() {
        let daily = ev("D", at(2026, 12, 1, 8), Some("FREQ=DAILY;INTERVAL=2;UNTIL=20261207T000000Z"));
        assert_eq!(occurrences(&daily, 0, at(2027, 1, 1, 0), &utc).len(), 3); // 1., 3., 5. (der 7. um 08 Uhr liegt nach UNTIL)
        let monthly = ev("M", at(2026, 1, 31, 9), Some("FREQ=MONTHLY"));
        let m = occurrences(&monthly, at(2026, 1, 1, 0), at(2026, 6, 1, 0), &utc);
        assert_eq!(m, vec![at(2026, 1, 31, 9), at(2026, 3, 31, 9), at(2026, 5, 31, 9)]); // Monate ohne 31. fallen weg
        let yearly = ev("Y", at(2020, 5, 3, 0), Some("FREQ=YEARLY"));
        assert_eq!(occurrences(&yearly, at(2026, 1, 1, 0), at(2027, 12, 31, 0), &utc).len(), 2);
    }

    #[test]
    fn local_time_follows_the_offset() {
        // Wöchentlich 18:00 Ortszeit, Winter +1 h, Sommer +2 h: die UTC-Zeit verschiebt sich mit.
        let offset = |t: i64| if t >= at(2027, 3, 28, 1) && t < at(2027, 10, 31, 1) { 7200 } else { 3600 };
        let e = ev("Chor", at(2027, 3, 22, 17), Some("FREQ=WEEKLY"));
        let all = occurrences(&e, at(2027, 3, 22, 0), at(2027, 4, 6, 0), &offset);
        assert_eq!(all, vec![at(2027, 3, 22, 17), at(2027, 3, 29, 16), at(2027, 4, 5, 16)]);
    }

    #[test]
    fn start_of_a_spoken_appointment() {
        use crate::calendar::DateSpec;
        let now = at(2026, 12, 19, 12); // Samstag 12 Uhr
        assert_eq!(resolve_start(DateSpec::None, 15, 0, now), at(2026, 12, 19, 15));
        assert_eq!(resolve_start(DateSpec::None, 9, 0, now), at(2026, 12, 20, 9));
        assert_eq!(resolve_start(DateSpec::Tomorrow, 8, 30, now), at(2026, 12, 20, 8) + 1800);
        assert_eq!(resolve_start(DateSpec::DayAfterTomorrow, 8, 0, now), at(2026, 12, 21, 8));
        assert_eq!(resolve_start(DateSpec::Weekday(2), 10, 0, now), at(2026, 12, 21, 10)); // Montag
        assert_eq!(resolve_start(DateSpec::Weekday(7), 9, 0, now), at(2026, 12, 26, 9)); // Samstag, Zeit vorbei
        assert_eq!(resolve_start(DateSpec::Date { day: 3, month: 1 }, 9, 0, now), at(2027, 1, 3, 9));
        assert_eq!(resolve_start(DateSpec::Date { day: 24, month: 12 }, 9, 0, now), at(2026, 12, 24, 9));
    }

    #[test]
    fn search_orders_upcoming_first_and_limits() {
        let now = at(2026, 12, 19, 12);
        let mut events = vec![
            ev("Zahnarzt vorbei", at(2026, 12, 10, 9), None),
            ev("zahnarzt später", at(2027, 1, 5, 9), None),
            ev("Zahnarzt bald", at(2026, 12, 21, 9), None),
            ev("Friseur", at(2026, 12, 22, 9), None),
            ev("Zahnarzt zu alt", at(2026, 10, 1, 9), None),
        ];
        events[3].description = "nicht dabei".into();
        let hits = search(&events, "ZAHNARZT", now, &utc);
        let titles: Vec<&str> = hits.iter().map(|h| h.title.as_str()).collect();
        assert_eq!(titles, ["Zahnarzt bald", "zahnarzt später", "Zahnarzt vorbei"]);
        assert!(search(&events, "  ", now, &utc).is_empty());
        let many: Vec<CalEvent> = (0..20).map(|i| ev("Tag", at(2026, 12, 20, 0) + i * DAY, None)).collect();
        assert_eq!(search(&many, "tag", now, &utc).len(), 20);
    }

    #[test]
    fn search_matches_location_description_and_umlauts() {
        let now = at(2026, 12, 19, 12);
        let mut e = ev("Treffen", at(2026, 12, 24, 15), None);
        e.location = "Café Müller".into();
        assert_eq!(search(&[e.clone()], "mueller", now, &utc).len(), 1);
        e.location.clear();
        e.description = "Geburtstag von Oma".into();
        assert_eq!(search(&[e], "geburtstag", now, &utc).len(), 1);
    }

    #[test]
    fn day_questions() {
        let offset = |_: i64| 3600;
        // Mitternacht des 21. Dezember in Ortszeit-Sekunden.
        let day = at(2026, 12, 21, 0);
        // Die Beispieltermine sind in UTC angegeben; Ortszeit = UTC + 1 Stunde.
        let events = vec![
            ev("Zahnarzt", at(2026, 12, 21, 14), None),
            ev("Frühstück", at(2026, 12, 21, 7), None),
            ev("Morgen", at(2026, 12, 22, 9), None),
            ev("Sport", at(2026, 12, 14, 17), Some("FREQ=WEEKLY")),
        ];
        let hits = day_hits(&events, day, &offset);
        let titles: Vec<&str> = hits.iter().map(|h| h.title.as_str()).collect();
        assert_eq!(titles, ["Frühstück", "Zahnarzt", "Sport"]);
        assert_eq!(
            day_text(&hits, day, 0, &offset),
            "Montag, 21. Dezember: Frühstück um 8:00 Uhr, Zahnarzt um 15:00 Uhr, Sport um 18:00 Uhr"
        );
        assert_eq!(
            day_text(&hits, day, 2, &offset),
            "Montag, 21. Dezember: Frühstück um 8:00 Uhr, Zahnarzt um 15:00 Uhr, und noch 1 weitere"
        );
        assert_eq!(day_text(&[], day, 0, &offset), "Montag, 21. Dezember: keine Termine");
    }

    #[test]
    fn spoken_text() {
        let offset = |_: i64| 3600;
        let hit = |t: &str, h: i64| Hit { start: at(2026, 12, 21, h), title: t.into(), location: String::new(), all_day: false };
        assert_eq!(spoken(&[], 0, &offset), "Nichts gefunden");
        assert_eq!(spoken(&[hit("Zahnarzt", 14)], 0, &offset), "Zahnarzt, Montag, 21. Dezember, 15:00 Uhr");
        let five: Vec<Hit> = (0..5).map(|i| hit("A", 8 + i)).collect();
        assert!(spoken(&five, 3, &offset).ends_with(". und noch 2 weitere"));
        let day = Hit { start: at(2026, 12, 24, 0), title: "Heiligabend".into(), location: "Zuhause".into(), all_day: true };
        assert_eq!(describe_hit(&day, &offset), "Heiligabend, Donnerstag, 24. Dezember, Zuhause");
    }
}
