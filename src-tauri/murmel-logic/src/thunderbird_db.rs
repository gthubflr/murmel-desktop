//! Liest die Termine aus der Kalender-Datenbank von Thunderbird (`calendar-data/*.sqlite`), nur
//! lesend. Der Aufbau ist der von `calStorageCalendar`: `cal_events`, `cal_properties`,
//! `cal_recurrence`. Zeiten stehen in Mikrosekunden seit 1970 (UTC), ganztägige Termine haben das
//! Flag 8.

use crate::calendar_db::CalEvent;
use rusqlite::Connection;
use std::collections::HashMap;

const ALL_DAY_FLAG: i64 = 8;

fn columns(conn: &Connection, table: &str) -> Vec<String> {
    let Ok(mut stmt) = conn.prepare(&format!("PRAGMA table_info({table})")) else {
        return Vec::new();
    };
    let rows = stmt.query_map([], |row| row.get::<_, String>(1));
    rows.map(|r| r.flatten().collect()).unwrap_or_default()
}

/// Eine Zeile `EXDATE…:20261209T180000Z` oder mit `TZID` (dann in Ortszeit) -> Unix-Sekunden.
fn exdate(line: &str, offset: &dyn Fn(i64) -> i64) -> Vec<i64> {
    let Some((head, values)) = line.split_once(':') else { return Vec::new() };
    let all_day = head.contains("VALUE=DATE") && !head.contains("DATE-TIME");
    values
        .split(',')
        .filter_map(|v| {
            let v = v.trim();
            let utc = v.ends_with('Z');
            let digits: String = v.chars().filter(|c| c.is_ascii_digit()).collect();
            if digits.len() < 8 {
                return None;
            }
            let num = |a: usize, b: usize| digits.get(a..b).and_then(|s| s.parse::<i64>().ok());
            let days = crate::calendar_db::days_from_civil(num(0, 4)?, num(4, 6)? as u32, num(6, 8)? as u32);
            let secs = if digits.len() >= 14 { num(8, 10)? * 3600 + num(10, 12)? * 60 + num(12, 14)? } else { 0 };
            let local = days * 86_400 + secs;
            Some(if utc || all_day { local } else { local - offset(local - offset(local)) })
        })
        .collect()
}

/// Alle Termine der Datenbank. `offset(utc)` liefert den Ortszeit-Versatz in Sekunden.
pub fn read_events(conn: &Connection, offset: &dyn Fn(i64) -> i64) -> Result<Vec<CalEvent>, String> {
    let have = columns(conn, "cal_events");
    for needed in ["id", "title", "event_start", "flags"] {
        if !have.iter().any(|c| c == needed) {
            return Err(format!("Spalte „{needed}“ fehlt in cal_events"));
        }
    }
    let rec_col = have.iter().any(|c| c == "recurrence_id");
    let sql = format!(
        "SELECT id, COALESCE(title,''), event_start, COALESCE(flags,0), {} FROM cal_events",
        if rec_col { "recurrence_id" } else { "NULL" }
    );
    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    struct Row {
        id: String,
        title: String,
        start: i64,
        all_day: bool,
        recurrence_id: Option<i64>,
    }
    let rows: Vec<Row> = stmt
        .query_map([], |r| {
            Ok(Row {
                id: r.get::<_, String>(0)?,
                title: r.get::<_, String>(1)?,
                start: r.get::<_, Option<i64>>(2)?.unwrap_or(0),
                all_day: r.get::<_, i64>(3)? & ALL_DAY_FLAG != 0,
                recurrence_id: r.get::<_, Option<i64>>(4)?,
            })
        })
        .map_err(|e| e.to_string())?
        .flatten()
        .collect();

    // Ort und Beschreibung aus cal_properties.
    let mut props: HashMap<(String, String), String> = HashMap::new();
    if let Ok(mut stmt) = conn.prepare(
        "SELECT item_id, key, value FROM cal_properties WHERE key IN ('LOCATION','DESCRIPTION')",
    ) {
        let found = stmt.query_map([], |r| {
            let value: String = match r.get_ref(2)? {
                rusqlite::types::ValueRef::Text(t) => String::from_utf8_lossy(t).into_owned(),
                rusqlite::types::ValueRef::Blob(b) => String::from_utf8_lossy(b).into_owned(),
                _ => String::new(),
            };
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, value))
        });
        if let Ok(found) = found {
            for (id, key, value) in found.flatten() {
                props.insert((id, key), value);
            }
        }
    }

    // Wiederholungsregeln und ausgenommene Tage.
    let mut rules: HashMap<String, (Option<String>, Vec<i64>)> = HashMap::new();
    if let Ok(mut stmt) = conn.prepare("SELECT item_id, icalString FROM cal_recurrence") {
        let found = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)));
        if let Ok(found) = found {
            for (id, text) in found.flatten() {
                let entry = rules.entry(id).or_default();
                for line in text.lines().map(str::trim) {
                    if let Some(rule) = line.strip_prefix("RRULE:") {
                        entry.0 = Some(rule.to_string());
                    } else if line.starts_with("EXDATE") {
                        entry.1.extend(exdate(line, offset));
                    }
                }
            }
        }
    }

    let micros = |v: i64| v / 1_000_000;
    // Abweichende Einzeltermine einer Serie: der ursprüngliche Beginn der Serie fällt dort weg.
    let mut replaced: HashMap<String, Vec<i64>> = HashMap::new();
    for row in &rows {
        if let Some(original) = row.recurrence_id {
            replaced.entry(row.id.clone()).or_default().push(micros(original));
        }
    }
    let mut out = Vec::new();
    for row in rows {
        let text = |key: &str| props.get(&(row.id.clone(), key.to_string())).cloned().unwrap_or_default();
        let (rrule, mut exdates) = if row.recurrence_id.is_some() {
            (None, Vec::new())
        } else {
            rules.get(&row.id).cloned().unwrap_or_default()
        };
        if row.recurrence_id.is_none() {
            exdates.extend(replaced.get(&row.id).cloned().unwrap_or_default());
        }
        out.push(CalEvent {
            title: row.title.clone(),
            location: text("LOCATION"),
            description: text("DESCRIPTION"),
            start: micros(row.start),
            all_day: row.all_day,
            rrule,
            exdates,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar_db::{search, spoken};

    fn db() -> Connection {
        let c = Connection::open_in_memory().unwrap();
        c.execute_batch(
            "CREATE TABLE cal_events (cal_id TEXT, id TEXT, time_created INTEGER, last_modified INTEGER, title TEXT,
                 priority INTEGER, privacy TEXT, ical_status TEXT, flags INTEGER, event_start INTEGER, event_start_tz TEXT,
                 event_end INTEGER, event_end_tz TEXT, event_stamp INTEGER, alarm_last_ack INTEGER, offline_journal INTEGER);
             CREATE TABLE cal_properties (cal_id TEXT, item_id TEXT, recurrence_id INTEGER, recurrence_id_tz TEXT, key TEXT, value BLOB);
             CREATE TABLE cal_recurrence (cal_id TEXT, item_id TEXT, icalString TEXT);",
        )
        .unwrap();
        c
    }

    fn at(y: i64, m: u32, d: u32, h: i64) -> i64 {
        crate::calendar_db::days_from_civil(y, m, d) * 86_400 + h * 3600
    }

    #[test]
    fn reads_titles_places_and_all_day() {
        let c = db();
        let t = at(2026, 12, 21, 14) * 1_000_000;
        c.execute("INSERT INTO cal_events (cal_id,id,title,flags,event_start) VALUES ('c','1','Zahnarzt',0,?1)", [t]).unwrap();
        c.execute("INSERT INTO cal_events (cal_id,id,title,flags,event_start) VALUES ('c','2','Feiertag',8,?1)", [at(2026, 12, 25, 0) * 1_000_000]).unwrap();
        c.execute("INSERT INTO cal_properties (cal_id,item_id,key,value) VALUES ('c','1','LOCATION','Praxis Müller')", []).unwrap();
        let events = read_events(&c, &|_| 3600).unwrap();
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].location, "Praxis Müller");
        assert!(!events[0].all_day && events[1].all_day);
        let now = at(2026, 12, 19, 12);
        let hits = search(&events, "zahnarzt", now, &|_| 3600);
        assert_eq!(spoken(&hits, 0, &|_| 3600), "Zahnarzt, Montag, 21. Dezember, 15:00 Uhr, Praxis Müller");
    }

    #[test]
    fn reads_recurrence_exdate_and_moved_occurrence() {
        let c = db();
        let start = at(2026, 12, 7, 17) * 1_000_000;
        c.execute("INSERT INTO cal_events (cal_id,id,title,flags,event_start) VALUES ('c','s','Sport',0,?1)", [start]).unwrap();
        c.execute("INSERT INTO cal_recurrence (cal_id,item_id,icalString) VALUES ('c','s','RRULE:FREQ=WEEKLY;COUNT=4\nEXDATE:20261214T170000Z')", []).unwrap();
        let events = read_events(&c, &|_| 0).unwrap();
        let now = at(2026, 12, 1, 0);
        assert_eq!(search(&events, "sport", now, &|_| 0).len(), 3); // 4 Wochen minus der ausgenommene
    }

    /// Gegen eine echte Datenbank von Thunderbird: `TB_TEST_DB=/pfad/local.sqlite cargo test --features sqlite -- --ignored`.
    #[test]
    #[ignore]
    fn real_thunderbird_database() {
        let Ok(path) = std::env::var("TB_TEST_DB") else { return };
        let conn = Connection::open_with_flags(&path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        let berlin = |t: i64| {
            // Winter (MEZ) für den Test: +1 Stunde.
            let _ = t;
            3600
        };
        let events = read_events(&conn, &berlin).unwrap();
        let now = at(2026, 12, 19, 12);
        let hits = search(&events, "rust", now, &berlin);
        assert_eq!(spoken(&hits, 0, &berlin), "Rust Termin, Montag, 28. Dezember, 14:30 Uhr");
        let allday = search(&events, "ganztag", now, &berlin);
        assert_eq!(spoken(&allday, 0, &berlin), "Ganztag Test, Samstag, 19. Dezember");
        let day = at(2026, 12, 28, 0);
        let hits = crate::calendar_db::day_hits(&events, day, &berlin);
        assert_eq!(
            crate::calendar_db::day_text(&hits, day, 0, &berlin),
            "Montag, 28. Dezember: Rust Termin um 14:30 Uhr"
        );
    }

    #[test]
    fn missing_columns_give_a_clear_error() {
        let c = Connection::open_in_memory().unwrap();
        c.execute_batch("CREATE TABLE cal_events (id TEXT)").unwrap();
        assert!(read_events(&c, &|_| 0).unwrap_err().contains("fehlt"));
    }
}
