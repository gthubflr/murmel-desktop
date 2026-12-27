//! Eigene Timer und Wecker (Windows): Zeitrechnung, Liste, Pausieren, Ablauf und Speichern.
//! Alles ohne Uhr und Dateien, damit es auf dem Host getestet werden kann: die aktuelle Zeit
//! kommt als Parameter herein.

use serde::{Deserialize, Serialize};

/// Ortszeit: Wochentag (1 = Sonntag … 7 = Samstag, wie `Calendar` unter Android) und Uhrzeit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalTime {
    pub weekday: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

/// Sekunden bis zum nächsten Klingeln eines Weckers um `hour:minute` (jeden Tag, oder am
/// `weekday`). Der Zeitpunkt liegt immer in der Zukunft: heute wenn die Zeit noch nicht
/// vorbei ist, sonst morgen bzw. in einer Woche.
pub fn seconds_until_alarm(now: LocalTime, hour: u8, minute: u8, weekday: Option<u8>) -> u32 {
    const DAY: i64 = 86_400;
    let now_of_day =
        i64::from(now.hour) * 3600 + i64::from(now.minute) * 60 + i64::from(now.second);
    let target_of_day = i64::from(hour) * 3600 + i64::from(minute) * 60;
    let days_ahead = match weekday {
        Some(w) => (i64::from(w) - i64::from(now.weekday)).rem_euclid(7),
        None => 0,
    };
    let mut diff = days_ahead * DAY + target_of_day - now_of_day;
    if diff <= 0 {
        diff += if weekday.is_some() { 7 * DAY } else { DAY };
    }
    diff as u32
}

const WEEKDAYS: [&str; 8] = [
    "", "Sonntag", "Montag", "Dienstag", "Mittwoch", "Donnerstag", "Freitag", "Samstag",
];

/// „Mittwoch, 07:00 Uhr“ bzw. bei täglichem Wecker „Heute, 07:00 Uhr“ / „Morgen, 07:00 Uhr“.
pub fn describe_alarm(now: LocalTime, hour: u8, minute: u8, weekday: Option<u8>) -> String {
    let when = match weekday {
        Some(w) => WEEKDAYS.get(usize::from(w)).copied().unwrap_or("").to_string(),
        None => {
            let now_of_day =
                i64::from(now.hour) * 3600 + i64::from(now.minute) * 60 + i64::from(now.second);
            let secs = i64::from(seconds_until_alarm(now, hour, minute, None));
            (if now_of_day + secs < 86_400 { "Heute" } else { "Morgen" }).to_string()
        }
    };
    format!("{when}, {hour:02}:{minute:02} Uhr")
}

/// Was beim Ablauf klingelt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fired {
    Timer,
    Alarm { hour: u8, minute: u8 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Item {
    Timer {
        id: u32,
        /// Ablaufzeit (Unix-Sekunden); bei pausierten Timern bedeutungslos.
        end: i64,
        /// Restsekunden, solange der Timer pausiert ist.
        paused: Option<u32>,
    },
    Alarm {
        id: u32,
        hour: u8,
        minute: u8,
        /// `Some`: wöchentlich an diesem Tag (wie ein Wecker mit Tagen in der Uhr-App).
        weekday: Option<u8>,
        /// Nächstes Klingeln (Unix-Sekunden).
        next: i64,
    },
}

impl Item {
    fn id(&self) -> u32 {
        match self {
            Item::Timer { id, .. } | Item::Alarm { id, .. } => *id,
        }
    }
}

/// „2:30“ oder „1:05:00“.
fn clock_text(seconds: i64) -> String {
    let (h, m, s) = (seconds / 3600, seconds % 3600 / 60, seconds % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Schedule {
    items: Vec<Item>,
    next_id: u32,
}

impl Schedule {
    /// Liest den gespeicherten Stand. Defekte oder leere Daten ergeben eine leere Liste.
    pub fn load(json: &str) -> Self {
        let mut schedule: Schedule = serde_json::from_str(json).unwrap_or_default();
        // Neue Nummern dürfen nie eine vorhandene treffen.
        let highest = schedule.items.iter().map(Item::id).max().unwrap_or(0);
        schedule.next_id = schedule.next_id.max(highest + 1);
        schedule
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    fn take_id(&mut self) -> u32 {
        self.next_id = self.next_id.max(1);
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn items(&self) -> &[Item] {
        &self.items
    }

    pub fn add_timer(&mut self, now: i64, seconds: u32) -> u32 {
        let id = self.take_id();
        self.items.push(Item::Timer { id, end: now + i64::from(seconds), paused: None });
        id
    }

    pub fn add_alarm(&mut self, now: i64, local: LocalTime, hour: u8, minute: u8, weekday: Option<u8>) -> u32 {
        let id = self.take_id();
        let next = now + i64::from(seconds_until_alarm(local, hour, minute, weekday));
        self.items.push(Item::Alarm { id, hour, minute, weekday, next });
        id
    }

    /// Pausiert den nächsten ablaufenden, laufenden Timer. `false`, wenn keiner läuft.
    pub fn pause_next_timer(&mut self, now: i64) -> bool {
        let target = self
            .items
            .iter()
            .enumerate()
            .filter_map(|(i, item)| match item {
                Item::Timer { end, paused: None, .. } => Some((i, *end)),
                _ => None,
            })
            .min_by_key(|(_, end)| *end)
            .map(|(i, _)| i);
        match target.map(|i| &mut self.items[i]) {
            Some(Item::Timer { end, paused, .. }) => {
                *paused = Some((*end - now).max(0) as u32);
                true
            }
            _ => false,
        }
    }

    /// Setzt den (ersten) pausierten Timer fort. `false`, wenn keiner pausiert ist.
    pub fn resume_timer(&mut self, now: i64) -> bool {
        for item in &mut self.items {
            if let Item::Timer { end, paused, .. } = item {
                if let Some(rest) = paused.take() {
                    *end = now + i64::from(rest);
                    return true;
                }
            }
        }
        false
    }

    /// Löscht den nächsten ablaufenden Timer. `false`, wenn es keinen gibt.
    pub fn delete_next_timer(&mut self, now: i64) -> bool {
        // Läuft einer: der, der als Nächster klingelt; sonst der pausierte mit dem kleinsten Rest.
        let remaining = |item: &Item| match item {
            Item::Timer { paused: Some(rest), .. } => Some((1u8, i64::from(*rest))),
            Item::Timer { end, .. } => Some((0u8, *end - now)),
            Item::Alarm { .. } => None,
        };
        let target = self
            .items
            .iter()
            .enumerate()
            .filter_map(|(i, item)| remaining(item).map(|key| (i, key)))
            .min_by_key(|(_, key)| *key)
            .map(|(i, _)| i);
        match target {
            Some(index) => {
                self.items.remove(index);
                true
            }
            None => false,
        }
    }

    pub fn delete_all_timers(&mut self) -> usize {
        let before = self.items.len();
        self.items.retain(|item| !matches!(item, Item::Timer { .. }));
        before - self.items.len()
    }

    /// Löscht einen Eintrag (Timer oder Wecker) anhand seiner Nummer. `false`, wenn es ihn nicht gibt.
    pub fn delete_id(&mut self, id: u32) -> bool {
        let before = self.items.len();
        self.items.retain(|item| item.id() != id);
        before != self.items.len()
    }

    /// Gibt es schon einen Wecker zu dieser Uhrzeit und diesem Wochentag (`None` = einmaliger Wecker)?
    pub fn has_alarm(&self, hour: u8, minute: u8, weekday: Option<u8>) -> bool {
        self.items.iter().any(|item| {
            matches!(item, Item::Alarm { hour: h, minute: m, weekday: w, .. }
                if *h == hour && *m == minute && *w == weekday)
        })
    }

    fn alarm_matches(item: &Item, time: Option<(u8, u8)>, days: &[u8]) -> bool {
        match item {
            Item::Alarm { hour, minute, weekday, .. } => {
                time.map_or(true, |t| t == (*hour, *minute))
                    && (days.is_empty() || weekday.is_some_and(|d| days.contains(&d)))
            }
            _ => false,
        }
    }

    /// Anzahl der Wecker, die zu Uhrzeit (falls angegeben) und Wochentagen (leer = alle) passen.
    pub fn count_alarms(&self, time: Option<(u8, u8)>, days: &[u8]) -> usize {
        self.items.iter().filter(|item| Self::alarm_matches(item, time, days)).count()
    }

    /// Löscht die Wecker, die zu Uhrzeit (falls angegeben) und Wochentagen (leer = alle) passen. Liefert die Zahl.
    pub fn delete_alarms(&mut self, time: Option<(u8, u8)>, days: &[u8]) -> usize {
        let before = self.items.len();
        self.items.retain(|item| !Self::alarm_matches(item, time, days));
        before - self.items.len()
    }

    /// Löscht alle Wecker. Liefert die Zahl.
    pub fn delete_all_alarms(&mut self) -> usize {
        let before = self.items.len();
        self.items.retain(|item| !matches!(item, Item::Alarm { .. }));
        before - self.items.len()
    }

    /// Löscht alle Timer und alle Wecker. Liefert die Zahl.
    pub fn clear(&mut self) -> usize {
        let count = self.items.len();
        self.items.clear();
        count
    }

    /// Löscht den nächsten Wecker. `false`, wenn es keinen gibt.
    pub fn delete_next_alarm(&mut self) -> bool {
        let target = self
            .items
            .iter()
            .enumerate()
            .filter_map(|(i, item)| match item {
                Item::Alarm { next, .. } => Some((i, *next)),
                _ => None,
            })
            .min_by_key(|(_, next)| *next)
            .map(|(i, _)| i);
        match target {
            Some(index) => {
                self.items.remove(index);
                true
            }
            None => false,
        }
    }

    /// Zeitpunkt des nächsten Weckers.
    pub fn next_alarm(&self) -> Option<(u8, u8, Option<u8>, i64)> {
        self.items
            .iter()
            .filter_map(|item| match item {
                Item::Alarm { hour, minute, weekday, next, .. } => Some((*hour, *minute, *weekday, *next)),
                _ => None,
            })
            .min_by_key(|alarm| alarm.3)
    }

    /// Entfernt abgelaufene Timer und Wecker und liefert, was klingelt. Wöchentliche Wecker
    /// (mit Wochentag) werden auf die nächste Woche gesetzt, Wecker ohne Tag klingeln einmal.
    pub fn due(&mut self, now: i64) -> Vec<Fired> {
        let mut fired = Vec::new();
        let mut kept = Vec::with_capacity(self.items.len());
        for item in self.items.drain(..) {
            match item {
                Item::Timer { end, paused: None, .. } if end <= now => fired.push(Fired::Timer),
                Item::Alarm { hour, minute, weekday: None, next, .. } if next <= now => {
                    fired.push(Fired::Alarm { hour, minute });
                }
                Item::Alarm { id, hour, minute, weekday: Some(day), mut next } if next <= now => {
                    fired.push(Fired::Alarm { hour, minute });
                    while next <= now {
                        next += 7 * 86_400;
                    }
                    kept.push(Item::Alarm { id, hour, minute, weekday: Some(day), next });
                }
                other => kept.push(other),
            }
        }
        self.items = kept;
        fired
    }

    /// Nach dem Programmstart: Was in der Zwischenzeit hätte klingeln müssen, klingelt nicht mehr.
    /// Abgelaufene Timer und einmalige Wecker werden verworfen, wöchentliche Wecker auf den nächsten
    /// Zeitpunkt gesetzt. Pausierte Timer bleiben. Liefert die Zahl der verworfenen Einträge.
    pub fn drop_missed(&mut self, now: i64) -> usize {
        let before = self.items.len();
        let mut kept = Vec::with_capacity(before);
        for item in self.items.drain(..) {
            match item {
                Item::Timer { end, paused: None, .. } if end <= now => {}
                Item::Alarm { weekday: None, next, .. } if next <= now => {}
                Item::Alarm { id, hour, minute, weekday: Some(day), mut next } => {
                    while next <= now {
                        next += 7 * 86_400;
                    }
                    kept.push(Item::Alarm { id, hour, minute, weekday: Some(day), next });
                }
                other => kept.push(other),
            }
        }
        self.items = kept;
        before - self.items.len()
    }

    /// Kurzer Text für „Weckerliste“: Wecker und Timer.
    pub fn summary(&self, now: i64, local: LocalTime) -> String {
        let mut alarms: Vec<(i64, String)> = Vec::new();
        let mut timers: Vec<(i64, String)> = Vec::new();
        for item in &self.items {
            match item {
                Item::Alarm { hour, minute, weekday, next, .. } => alarms.push((
                    *next,
                    format!("Wecker {}", describe_alarm(local, *hour, *minute, *weekday)),
                )),
                Item::Timer { end, paused, .. } => {
                    let (rest, note) = match paused {
                        Some(rest) => (i64::from(*rest), " (pausiert)"),
                        None => ((*end - now).max(0), ""),
                    };
                    timers.push((rest, format!("Timer {}{note}", clock_text(rest))));
                }
            }
        }
        alarms.sort_by_key(|a| a.0);
        timers.sort_by_key(|t| t.0);
        let parts: Vec<String> = alarms.into_iter().chain(timers).map(|(_, text)| text).collect();
        if parts.is_empty() {
            "Keine Timer oder Wecker".to_string()
        } else {
            parts.join(", ")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WED: u8 = 4;

    fn at(weekday: u8, hour: u8, minute: u8, second: u8) -> LocalTime {
        LocalTime { weekday, hour, minute, second }
    }

    // ---- Zeitrechnung ----

    #[test]
    fn alarm_later_today_and_tomorrow() {
        assert_eq!(seconds_until_alarm(at(WED, 6, 0, 0), 7, 0, None), 3600);
        assert_eq!(seconds_until_alarm(at(WED, 8, 0, 0), 7, 0, None), 23 * 3600);
    }

    #[test]
    fn alarm_exactly_now_rings_tomorrow() {
        assert_eq!(seconds_until_alarm(at(WED, 7, 0, 0), 7, 0, None), 24 * 3600);
    }

    #[test]
    fn alarm_on_a_weekday() {
        assert_eq!(seconds_until_alarm(at(WED, 6, 0, 0), 7, 0, Some(WED)), 3600);
        assert_eq!(seconds_until_alarm(at(WED, 8, 0, 0), 7, 0, Some(WED)), 7 * 86400 - 3600);
        // Freitag (6) ab Mittwoch: 2 Tage plus Differenz der Uhrzeit
        assert_eq!(seconds_until_alarm(at(WED, 6, 0, 0), 6, 0, Some(6)), 2 * 86400);
        // Montag (2) ab Mittwoch: 5 Tage
        assert_eq!(seconds_until_alarm(at(WED, 7, 0, 0), 7, 0, Some(2)), 5 * 86400);
        // Sonntag (1) ab Samstag (7): 1 Tag
        assert_eq!(seconds_until_alarm(at(7, 12, 0, 0), 12, 0, Some(1)), 86400);
    }

    #[test]
    fn alarm_descriptions() {
        assert_eq!(describe_alarm(at(WED, 6, 0, 0), 7, 0, Some(WED)), "Mittwoch, 07:00 Uhr");
        assert_eq!(describe_alarm(at(WED, 6, 0, 0), 7, 5, None), "Heute, 07:05 Uhr");
        assert_eq!(describe_alarm(at(WED, 8, 0, 0), 7, 0, None), "Morgen, 07:00 Uhr");
    }

    // ---- Timer ----

    #[test]
    fn a_timer_rings_when_its_time_has_come() {
        let mut s = Schedule::default();
        s.add_timer(1000, 30);
        assert!(s.due(1029).is_empty());
        assert_eq!(s.due(1030), vec![Fired::Timer]);
        assert!(s.items().is_empty());
    }

    #[test]
    fn timers_can_be_paused_and_resumed_with_the_rest_kept() {
        let mut s = Schedule::default();
        s.add_timer(1000, 100);
        assert!(s.pause_next_timer(1040)); // 60 s Rest
        assert!(s.due(5000).is_empty(), "pausiert klingelt nicht");
        assert!(!s.pause_next_timer(1050), "kein laufender Timer mehr");
        assert!(s.resume_timer(2000));
        assert!(s.due(2059).is_empty());
        assert_eq!(s.due(2060), vec![Fired::Timer]);
        assert!(!s.resume_timer(3000));
    }

    #[test]
    fn delete_removes_the_timer_that_rings_first() {
        let mut s = Schedule::default();
        s.add_timer(0, 600);
        s.add_timer(0, 60);
        assert!(s.delete_next_timer(0));
        assert_eq!(s.items().len(), 1);
        match &s.items()[0] {
            Item::Timer { end, .. } => assert_eq!(*end, 600),
            other => panic!("{other:?}"),
        }
        assert!(s.delete_next_timer(0));
        assert!(!s.delete_next_timer(0));
    }

    #[test]
    fn delete_all_timers_keeps_alarms() {
        let mut s = Schedule::default();
        s.add_timer(0, 60);
        s.add_timer(0, 90);
        s.add_alarm(0, at(WED, 6, 0, 0), 7, 0, None);
        assert_eq!(s.delete_all_timers(), 2);
        assert_eq!(s.items().len(), 1);
    }

    // ---- Wecker ----

    #[test]
    fn finds_and_deletes_alarms_by_time_and_days() {
        let mut s = Schedule::default();
        s.add_alarm(0, at(WED, 5, 0, 0), 6, 0, Some(2));
        s.add_alarm(0, at(WED, 5, 0, 0), 6, 0, Some(3));
        s.add_alarm(0, at(WED, 5, 0, 0), 7, 30, Some(2));
        s.add_alarm(0, at(WED, 5, 0, 0), 6, 0, None);
        assert!(s.has_alarm(6, 0, Some(2)));
        assert!(!s.has_alarm(6, 0, Some(4)));
        assert!(s.has_alarm(6, 0, None));
        // Nur Dienstag um 6 Uhr.
        assert_eq!(s.delete_alarms(Some((6, 0)), &[3]), 1);
        assert!(!s.has_alarm(6, 0, Some(3)));
        // Alle um 7:30, egal an welchem Tag.
        assert_eq!(s.delete_alarms(Some((7, 30)), &[]), 1);
        assert_eq!(s.items().len(), 2);
    }

    #[test]
    fn alarm_without_a_day_rings_once() {
        let mut s = Schedule::default();
        s.add_alarm(1_000_000, at(WED, 6, 0, 0), 7, 0, None);
        assert!(s.due(1_000_000 + 3599).is_empty());
        assert_eq!(s.due(1_000_000 + 3600), vec![Fired::Alarm { hour: 7, minute: 0 }]);
        assert!(s.items().is_empty(), "einmaliger Wecker ist danach weg");
    }

    #[test]
    fn weekly_alarm_moves_one_week_ahead() {
        let mut s = Schedule::default();
        s.add_alarm(0, at(WED, 6, 0, 0), 7, 0, Some(WED));
        assert_eq!(s.due(3600), vec![Fired::Alarm { hour: 7, minute: 0 }]);
        assert_eq!(s.next_alarm().unwrap().3, 3600 + 7 * 86400);
    }

    #[test]
    fn next_alarm_is_the_earliest() {
        let mut s = Schedule::default();
        s.add_alarm(0, at(WED, 6, 0, 0), 9, 0, None);
        s.add_alarm(0, at(WED, 6, 0, 0), 7, 30, None);
        assert_eq!(s.next_alarm().map(|a| (a.0, a.1)), Some((7, 30)));
        assert!(s.delete_next_alarm());
        assert_eq!(s.next_alarm().map(|a| (a.0, a.1)), Some((9, 0)));
        assert!(s.delete_next_alarm());
        assert!(!s.delete_next_alarm());
        assert!(s.next_alarm().is_none());
    }

    // ---- Speichern ----

    #[test]
    fn saved_state_round_trips() {
        let mut s = Schedule::default();
        s.add_timer(100, 60);
        s.add_alarm(100, at(WED, 6, 0, 0), 7, 0, Some(5));
        s.pause_next_timer(110);
        let loaded = Schedule::load(&s.to_json());
        assert_eq!(loaded, s);
    }

    #[test]
    fn broken_or_empty_data_gives_an_empty_list() {
        assert!(Schedule::load("{kaputt").items().is_empty());
        assert!(Schedule::load("").items().is_empty());
        assert!(Schedule::load("[]").items().is_empty());
        assert!(Schedule::load(r#"{"items":[{"kind":"banane"}],"next_id":3}"#).items().is_empty());
    }

    #[test]
    fn ids_stay_unique_after_loading() {
        let mut s = Schedule::default();
        let a = s.add_timer(0, 10);
        let mut loaded = Schedule::load(&s.to_json());
        let b = loaded.add_timer(0, 10);
        assert_ne!(a, b);
    }

    #[test]
    fn restart_drops_missed_timers_and_one_shot_alarms() {
        let mut s = Schedule::default();
        s.add_timer(0, 60); // endet bei 60
        s.add_timer(0, 600); // endet bei 600
        s.add_alarm(0, at(WED, 6, 0, 0), 7, 0, None); // klingelt bei 3600
        assert_eq!(s.drop_missed(1000), 2, "Timer 60 und der Wecker sind verpasst");
        assert_eq!(s.items().len(), 1);
        assert!(s.due(1000).is_empty(), "nach dem Start klingelt nichts sofort");
    }

    #[test]
    fn restart_moves_weekly_alarms_forward_and_keeps_paused_timers() {
        let mut s = Schedule::default();
        s.add_alarm(0, at(WED, 6, 0, 0), 7, 0, Some(WED)); // erster Termin bei 3600
        s.add_timer(0, 100);
        s.pause_next_timer(10); // pausiert mit 90 s Rest
        let week = 7 * 86_400;
        assert_eq!(s.drop_missed(3 * week), 0, "nichts wird gelöscht");
        let (_, _, _, next) = s.next_alarm().unwrap();
        assert!(next > 3 * week, "nächster Termin liegt in der Zukunft: {next}");
        assert!(next <= 3 * week + week, "und höchstens eine Woche entfernt: {next}");
        assert!(s.due(3 * week).is_empty());
        assert!(s.resume_timer(3 * week), "der pausierte Timer ist noch da");
    }

    #[test]
    fn single_items_and_all_alarms_can_be_deleted() {
        let mut s = Schedule::default();
        let timer = s.add_timer(0, 60);
        let alarm1 = s.add_alarm(0, at(WED, 6, 0, 0), 7, 0, None);
        let _alarm2 = s.add_alarm(0, at(WED, 6, 0, 0), 8, 0, Some(WED));
        assert!(s.delete_id(timer));
        assert!(!s.delete_id(timer), "zweites Mal gibt es ihn nicht mehr");
        assert!(s.delete_id(alarm1));
        assert_eq!(s.items().len(), 1);
        s.add_timer(0, 30);
        assert_eq!(s.delete_all_alarms(), 1, "nur Wecker");
        assert_eq!(s.items().len(), 1);
        assert_eq!(s.clear(), 1);
        assert!(s.items().is_empty());
        assert_eq!(s.clear(), 0);
    }

    #[test]
    fn summary_lists_alarms_and_timers() {
        let mut s = Schedule::default();
        assert_eq!(s.summary(0, at(WED, 6, 0, 0)), "Keine Timer oder Wecker");
        s.add_alarm(0, at(WED, 6, 0, 0), 7, 0, Some(WED));
        s.add_timer(0, 150);
        let text = s.summary(0, at(WED, 6, 0, 0));
        assert!(text.contains("Wecker Mittwoch, 07:00 Uhr"), "{text}");
        assert!(text.contains("Timer 2:30"), "{text}");
    }
}
