use chrono::{DateTime, Duration as ChronoDuration, Local, NaiveDateTime, NaiveTime, TimeZone, Utc};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::db;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReminderEntry {
    pub id: i64,
    pub title: String,
    pub due_at: i64,
    pub repeat: String,
    pub done: bool,
    pub notified: bool,
    pub tab_url: String,
}

#[derive(Debug, Default)]
pub struct ReminderStore {
    pub entries: Vec<ReminderEntry>,
    db_path: Option<PathBuf>,
    next_mem_id: i64,
}

impl ReminderStore {
    pub fn in_memory() -> Self {
        Self {
            entries: Vec::new(),
            db_path: None,
            next_mem_id: 1,
        }
    }

    pub fn load() -> Self {
        if super::is_private_mode() {
            return Self::in_memory();
        }
        Self::load_from_path(db::default_db_path())
    }

    pub fn load_from_path(db_path: PathBuf) -> Self {
        let entries = Self::read_from_sqlite(&db_path).unwrap_or_default();
        let next_mem_id = entries.iter().map(|e| e.id).max().unwrap_or(0) + 1;
        Self {
            entries,
            db_path: Some(db_path),
            next_mem_id,
        }
    }

    fn read_from_sqlite(db_path: &Path) -> rusqlite::Result<Vec<ReminderEntry>> {
        let conn = db::open_at(db_path)?;
        let mut stmt = conn.prepare(
            "SELECT id, title, due_at, repeat, done, notified, tab_url
             FROM reminders
             ORDER BY done ASC, due_at ASC, id ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(ReminderEntry {
                id: row.get(0)?,
                title: row.get(1)?,
                due_at: row.get(2)?,
                repeat: row.get(3)?,
                done: row.get::<_, i64>(4)? != 0,
                notified: row.get::<_, i64>(5)? != 0,
                tab_url: row.get(6)?,
            })
        })?;
        let mut out = Vec::new();
        for item in rows.flatten() {
            out.push(item);
        }
        Ok(out)
    }

    fn sort_entries(&mut self) {
        self.entries
            .sort_by_key(|e| (e.done, e.due_at, e.id));
    }

    pub fn pending_count(&self) -> usize {
        self.entries.iter().filter(|e| !e.done).count()
    }

    pub fn add(
        &mut self,
        title: String,
        due_at: i64,
        repeat: String,
        tab_url: String,
    ) -> Result<ReminderEntry, String> {
        let clean_title = title.trim().to_string();
        if clean_title.is_empty() {
            return Err("Reminder title cannot be empty.".to_string());
        }
        let norm_repeat = match repeat.trim().to_ascii_lowercase().as_str() {
            "daily" => "daily".to_string(),
            "weekly" => "weekly".to_string(),
            _ => "none".to_string(),
        };
        let clean_url = tab_url.trim().to_string();

        let id = if let Some(ref db_path) = self.db_path {
            let _guard = db::write_lock().lock().unwrap_or_else(|e| e.into_inner());
            let conn = db::open_at(db_path).map_err(|e| format!("DB error: {e}"))?;
            conn.execute(
                "INSERT INTO reminders (title, due_at, repeat, done, notified, tab_url)
                 VALUES (?1, ?2, ?3, 0, 0, ?4)",
                params![&clean_title, due_at, &norm_repeat, &clean_url],
            )
            .map_err(|e| format!("DB insert error: {e}"))?;
            conn.last_insert_rowid()
        } else {
            let id = self.next_mem_id;
            self.next_mem_id += 1;
            id
        };

        let entry = ReminderEntry {
            id,
            title: clean_title,
            due_at,
            repeat: norm_repeat,
            done: false,
            notified: false,
            tab_url: clean_url,
        };
        self.entries.push(entry.clone());
        self.sort_entries();
        Ok(entry)
    }

    pub fn toggle_done(&mut self, id: i64) {
        let Some(entry) = self.entries.iter_mut().find(|e| e.id == id) else {
            return;
        };
        entry.done = !entry.done;
        let done_val = if entry.done { 1i64 } else { 0i64 };
        if let Some(ref db_path) = self.db_path {
            let _guard = db::write_lock().lock().unwrap_or_else(|e| e.into_inner());
            if let Ok(conn) = db::open_at(db_path) {
                let _ = conn.execute(
                    "UPDATE reminders SET done = ?1 WHERE id = ?2",
                    params![done_val, id],
                );
            }
        }
        self.sort_entries();
    }

    pub fn delete(&mut self, id: i64) {
        let before = self.entries.len();
        self.entries.retain(|e| e.id != id);
        if self.entries.len() == before {
            return;
        }
        if let Some(ref db_path) = self.db_path {
            let _guard = db::write_lock().lock().unwrap_or_else(|e| e.into_inner());
            if let Ok(conn) = db::open_at(db_path) {
                let _ = conn.execute("DELETE FROM reminders WHERE id = ?1", params![id]);
            }
        }
    }

    /// Collects all undone, unnotified reminders with `due_at <= now_unix`.
    /// Repeating reminders automatically roll forward to their next occurrence;
    /// one-shot reminders are marked `notified = true`.
    pub fn take_due_reminders(&mut self, now_unix: i64) -> Vec<ReminderEntry> {
        let mut fired = Vec::new();
        let mut updates: Vec<(i64, i64, bool)> = Vec::new();

        for entry in &mut self.entries {
            if entry.done || entry.notified || entry.due_at > now_unix {
                continue;
            }
            fired.push(entry.clone());
            match entry.repeat.as_str() {
                "daily" => {
                    let step = 86_400i64;
                    while entry.due_at <= now_unix {
                        entry.due_at += step;
                    }
                    entry.notified = false;
                }
                "weekly" => {
                    let step = 7 * 86_400i64;
                    while entry.due_at <= now_unix {
                        entry.due_at += step;
                    }
                    entry.notified = false;
                }
                _ => {
                    entry.notified = true;
                }
            }
            updates.push((entry.id, entry.due_at, entry.notified));
        }

        if !updates.is_empty() {
            if let Some(ref db_path) = self.db_path {
                let _guard = db::write_lock().lock().unwrap_or_else(|e| e.into_inner());
                if let Ok(mut conn) = db::open_at(db_path) {
                    if let Ok(tx) = conn.transaction() {
                        for (id, due_at, notified) in updates {
                            let _ = tx.execute(
                                "UPDATE reminders SET due_at = ?1, notified = ?2 WHERE id = ?3",
                                params![due_at, if notified { 1i64 } else { 0i64 }, id],
                            );
                        }
                        let _ = tx.commit();
                    }
                }
            }
            self.sort_entries();
        }

        fired
    }
}

/// Parses human-friendly local due inputs:
/// - Relative: `10m`, `30min`, `2h`, `1d`, `1w` (optional leading `in `)
/// - Clock time today (rolls to tomorrow if already passed): `14:30`, `9:05`
/// - Full local datetime: `YYYY-MM-DD HH:MM` or `YYYY-MM-DDTHH:MM`
pub fn parse_due_input(input: &str, now_local: DateTime<Local>) -> Result<i64, String> {
    let raw = input.trim();
    if raw.is_empty() {
        return Err("Enter when to remind (e.g. 15m, 2h, 18:30, or 2026-12-23 09:00).".to_string());
    }
    let lowered = raw.to_ascii_lowercase();
    let rel = lowered.strip_prefix("in ").unwrap_or(&lowered).trim();

    if let Some(secs) = parse_relative_seconds(rel) {
        return Ok(now_local.timestamp() + secs);
    }

    if let Ok(t) = NaiveTime::parse_from_str(raw, "%H:%M") {
        let today = now_local.date_naive();
        let candidate_naive = today.and_time(t);
        let candidate = resolve_local_datetime(candidate_naive)?;
        if candidate.timestamp() <= now_local.timestamp() {
            let tomorrow_naive = (today + ChronoDuration::days(1)).and_time(t);
            let tomorrow = resolve_local_datetime(tomorrow_naive)?;
            return Ok(tomorrow.timestamp());
        }
        return Ok(candidate.timestamp());
    }

    let normalized_dt = raw.replace('T', " ");
    if let Ok(dt) = NaiveDateTime::parse_from_str(&normalized_dt, "%Y-%m-%d %H:%M") {
        let local_dt = resolve_local_datetime(dt)?;
        return Ok(local_dt.timestamp());
    }

    Err("Use 15m, 2h, 1d, HH:MM (e.g. 18:30), or YYYY-MM-DD HH:MM.".to_string())
}

fn parse_relative_seconds(s: &str) -> Option<i64> {
    let split_idx = s.find(|c: char| !c.is_ascii_digit())?;
    if split_idx == 0 {
        return None;
    }
    let amount: i64 = s[..split_idx].parse().ok()?;
    if amount <= 0 {
        return None;
    }
    let unit = s[split_idx..].trim();
    let mult = match unit {
        "s" | "sec" | "secs" | "second" | "seconds" => 1,
        "m" | "min" | "mins" | "minute" | "minutes" => 60,
        "h" | "hr" | "hrs" | "hour" | "hours" => 3_600,
        "d" | "day" | "days" => 86_400,
        "w" | "wk" | "wks" | "week" | "weeks" => 7 * 86_400,
        _ => return None,
    };
    amount.checked_mul(mult)
}

fn resolve_local_datetime(naive: NaiveDateTime) -> Result<DateTime<Local>, String> {
    match Local.from_local_datetime(&naive) {
        chrono::LocalResult::Single(dt) => Ok(dt),
        chrono::LocalResult::Ambiguous(a, _) => Ok(a),
        chrono::LocalResult::None => Err("Invalid local date/time (DST gap).".to_string()),
    }
}

pub fn format_due_label(due_at: i64, now_local: DateTime<Local>) -> String {
    let Some(utc) = DateTime::<Utc>::from_timestamp(due_at, 0) else {
        return "—".to_string();
    };
    let local_dt = utc.with_timezone(&Local);
    let today = now_local.date_naive();
    let target = local_dt.date_naive();
    if target == today {
        format!("Today {}", local_dt.format("%H:%M"))
    } else if target == today + ChronoDuration::days(1) {
        format!("Tomorrow {}", local_dt.format("%H:%M"))
    } else if target == today - ChronoDuration::days(1) {
        format!("Yesterday {}", local_dt.format("%H:%M"))
    } else {
        local_dt.format("%b %d, %H:%M").to_string()
    }
}

fn escape_ics_text(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace(';', "\\;")
        .replace(',', "\\,")
        .replace('\r', "")
        .replace('\n', "\\n")
}

/// Generates a standards-compliant RFC 5545 `.ics` file for a reminder so it can be
/// imported into Google Calendar, Apple Calendar, Thunderbird, or any phone calendar app.
pub fn format_ics(entry: &ReminderEntry) -> String {
    let start_utc = DateTime::<Utc>::from_timestamp(entry.due_at, 0).unwrap_or_else(Utc::now);
    let end_utc = start_utc + ChronoDuration::minutes(15);
    let stamp_utc = Utc::now();

    let dtstart = start_utc.format("%Y%m%dT%H%M%SZ");
    let dtend = end_utc.format("%Y%m%dT%H%M%SZ");
    let dtstamp = stamp_utc.format("%Y%m%dT%H%M%SZ");
    let summary = escape_ics_text(&entry.title);

    let mut lines = vec![
        "BEGIN:VCALENDAR".to_string(),
        "VERSION:2.0".to_string(),
        "PRODID:-//Ixo Browser//Reminders//EN".to_string(),
        "CALSCALE:GREGORIAN".to_string(),
        "BEGIN:VEVENT".to_string(),
        format!("UID:ixo-reminder-{}@ixo.local", entry.id),
        format!("DTSTAMP:{dtstamp}"),
        format!("DTSTART:{dtstart}"),
        format!("DTEND:{dtend}"),
        format!("SUMMARY:{summary}"),
    ];

    if !entry.tab_url.is_empty() {
        lines.push(format!(
            "DESCRIPTION:{}",
            escape_ics_text(&format!("Saved from Ixo: {}", entry.tab_url))
        ));
        if entry.tab_url.starts_with("http://") || entry.tab_url.starts_with("https://") {
            lines.push(format!("URL:{}", entry.tab_url));
        }
    }

    match entry.repeat.as_str() {
        "daily" => lines.push("RRULE:FREQ=DAILY".to_string()),
        "weekly" => lines.push("RRULE:FREQ=WEEKLY".to_string()),
        _ => {}
    }

    lines.extend([
        "BEGIN:VALARM".to_string(),
        "ACTION:DISPLAY".to_string(),
        format!("DESCRIPTION:{summary}"),
        "TRIGGER:PT0S".to_string(),
        "END:VALARM".to_string(),
        "END:VEVENT".to_string(),
        "END:VCALENDAR".to_string(),
    ]);

    format!("{}\r\n", lines.join("\r\n"))
}

pub fn sanitize_ntfy_topic(topic: &str) -> String {
    topic
        .trim()
        .trim_start_matches("https://ntfy.sh/")
        .trim_start_matches("http://ntfy.sh/")
        .trim_start_matches("ntfy.sh/")
        .trim_matches('/')
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect()
}

/// Optional 1-shot scheduled push to the user's `ntfy.sh` topic so their phone receives
/// the reminder even if the desktop is turned off. Does nothing when `topic` is empty.
pub fn schedule_ntfy_push(topic: &str, entry: &ReminderEntry) {
    let clean_topic = sanitize_ntfy_topic(topic);
    if clean_topic.is_empty() {
        return;
    }
    let url = format!("https://ntfy.sh/{clean_topic}");
    let title = entry.title.clone();
    let due_at = entry.due_at;
    let tab_url = entry.tab_url.clone();

    std::thread::spawn(move || {
        let agent = ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(10))
            .build();
        let mut req = agent
            .post(&url)
            .set("Title", "Ixo Reminder")
            .set("Tags", "alarm_clock");

        let now = Utc::now().timestamp();
        if due_at > now + 5 {
            req = req.set("At", &due_at.to_string());
        }
        if tab_url.starts_with("http://") || tab_url.starts_with("https://") {
            req = req.set("Click", &tab_url);
        }
        if let Err(err) = req.send_string(&title) {
            eprintln!("[ixo][reminders] ntfy.sh push failed: {err}");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_db_path(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        std::env::temp_dir().join(format!("ixo_reminders_test_{label}_{nanos}.db"))
    }

    #[test]
    fn test_sqlite_reminder_crud_and_repeat() {
        let path = temp_db_path("crud");
        let mut store = ReminderStore::load_from_path(path.clone());
        assert!(store.entries.is_empty());

        let r1 = store
            .add("Standup".into(), 1_700_000_000, "daily".into(), "https://meet.google.com".into())
            .expect("add daily");
        let r2 = store
            .add("Pay rent".into(), 1_700_000_100, "none".into(), String::new())
            .expect("add once");
        assert_eq!(store.pending_count(), 2);

        // Reload from SQLite and verify persistence
        let mut reloaded = ReminderStore::load_from_path(path.clone());
        assert_eq!(reloaded.entries.len(), 2);
        assert_eq!(reloaded.entries[0].title, "Standup");

        // Trigger both due reminders
        let fired = reloaded.take_due_reminders(1_700_000_200);
        assert_eq!(fired.len(), 2);

        // Daily reminder rolled forward +1d and stays unnotified; one-shot is marked notified
        let standup = reloaded.entries.iter().find(|e| e.id == r1.id).unwrap();
        assert_eq!(standup.due_at, 1_700_000_000 + 86_400);
        assert!(!standup.notified);

        let rent = reloaded.entries.iter().find(|e| e.id == r2.id).unwrap();
        assert!(rent.notified);

        // Toggle done & delete
        reloaded.toggle_done(r2.id);
        assert!(reloaded.entries.iter().find(|e| e.id == r2.id).unwrap().done);
        reloaded.delete(r1.id);
        assert_eq!(reloaded.entries.len(), 1);

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn test_parse_due_input_relative_and_absolute() {
        let now = Local.with_ymd_and_hms(2026, 12, 22, 10, 0, 0).unwrap();

        let in_15m = parse_due_input("15m", now).expect("15m");
        assert_eq!(in_15m, now.timestamp() + 900);

        let in_2h = parse_due_input("in 2h", now).expect("in 2h");
        assert_eq!(in_2h, now.timestamp() + 7200);

        // 14:30 today (future)
        let today_1430 = parse_due_input("14:30", now).expect("14:30");
        let expected_today = Local.with_ymd_and_hms(2026, 12, 22, 14, 30, 0).unwrap();
        assert_eq!(today_1430, expected_today.timestamp());

        // 08:00 already passed -> rolls to tomorrow
        let tomorrow_0800 = parse_due_input("08:00", now).expect("08:00");
        let expected_tomorrow = Local.with_ymd_and_hms(2026, 12, 23, 8, 0, 0).unwrap();
        assert_eq!(tomorrow_0800, expected_tomorrow.timestamp());

        // Full date+time
        let full = parse_due_input("2026-12-25 09:15", now).expect("full");
        let expected_full = Local.with_ymd_and_hms(2026, 12, 25, 9, 15, 0).unwrap();
        assert_eq!(full, expected_full.timestamp());
    }

    #[test]
    fn test_format_ics_and_ntfy_sanitize() {
        let entry = ReminderEntry {
            id: 42,
            title: "Review PR; merge".into(),
            due_at: 1_766_400_000,
            repeat: "weekly".into(),
            done: false,
            notified: false,
            tab_url: "https://github.com/ixo-project/ixo".into(),
        };
        let ics = format_ics(&entry);
        assert!(ics.contains("BEGIN:VCALENDAR"));
        assert!(ics.contains("SUMMARY:Review PR\\; merge"));
        assert!(ics.contains("RRULE:FREQ=WEEKLY"));
        assert!(ics.contains("URL:https://github.com/ixo-project/ixo"));
        assert!(ics.contains("BEGIN:VALARM"));
        assert!(ics.contains("END:VCALENDAR"));

        assert_eq!(
            sanitize_ntfy_topic("https://ntfy.sh/ixo-sho_123/"),
            "ixo-sho_123"
        );
    }
}
