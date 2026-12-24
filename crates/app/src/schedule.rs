//! Tareas programadas por instancia (backups y reinicios) persistidas en
//! `<root>/schedules.json`.

use std::fs;
use std::io;
use std::path::Path;

use chrono::{DateTime, Datelike, Duration, Local, TimeZone, Timelike};
use serde::{Deserialize, Serialize};

pub const DAY_NAMES: [&str; 7] = ["Lun", "Mar", "Mié", "Jue", "Vie", "Sáb", "Dom"];

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum ScheduleKind {
    Backup,
    Restart,
}

impl ScheduleKind {
    pub fn label(self) -> &'static str {
        match self {
            ScheduleKind::Backup => "Backup",
            ScheduleKind::Restart => "Reinicio",
        }
    }

    pub fn verb(self) -> &'static str {
        match self {
            ScheduleKind::Backup => "backup",
            ScheduleKind::Restart => "reinicio",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Schedule {
    pub id: u64,
    pub instance_id: i64,
    pub kind: ScheduleKind,
    pub hour: u8,
    pub minute: u8,
    /// Días de la semana (0 = lunes). Vacío o 7 días = todos los días.
    #[serde(default)]
    pub days: Vec<u8>,
    pub enabled: bool,
    #[serde(default)]
    pub last_run: Option<i64>,
}

impl Schedule {
    pub fn new(
        id: u64,
        instance_id: i64,
        kind: ScheduleKind,
        hour: u8,
        minute: u8,
        mut days: Vec<u8>,
    ) -> Schedule {
        days.sort_unstable();
        days.dedup();
        Schedule {
            id,
            instance_id,
            kind,
            hour: hour.min(23),
            minute: minute.min(59),
            days,
            enabled: true,
            last_run: None,
        }
    }

    pub fn time_label(&self) -> String {
        format!("{:02}:{:02}", self.hour, self.minute)
    }

    pub fn days_label(&self) -> String {
        if self.days.is_empty() || self.days.len() >= 7 {
            return "Diario".to_string();
        }
        if self.days == [0, 1, 2, 3, 4] {
            return "Lun–Vie".to_string();
        }
        if self.days == [5, 6] {
            return "Fin de semana".to_string();
        }
        self.days
            .iter()
            .filter(|d| (**d as usize) < 7)
            .map(|d| DAY_NAMES[*d as usize])
            .collect::<Vec<_>>()
            .join(" ")
    }

    pub fn label(&self) -> String {
        format!("{} · {}", self.kind.label(), self.time_label())
    }

    pub fn schedule_label(&self) -> String {
        format!("{} · {}", self.days_label(), self.time_label())
    }
}

fn allowed_day(sched: &Schedule, weekday_monday_zero: u8) -> bool {
    sched.days.is_empty()
        || sched.days.len() >= 7
        || sched.days.contains(&weekday_monday_zero)
}

/// Próxima ejecución a partir de `now` (hora local).
pub fn next_run(sched: &Schedule, now: DateTime<Local>) -> DateTime<Local> {
    let hour = sched.hour.min(23) as u32;
    let minute = sched.minute.min(59) as u32;
    let today = now.date_naive();
    for offset in 0..=8i64 {
        let date = today + Duration::days(offset);
        let weekday = date.weekday().num_days_from_monday() as u8;
        if !allowed_day(sched, weekday) {
            continue;
        }
        let Some(naive) = date.and_hms_opt(hour, minute, 0) else {
            continue;
        };
        if let Some(dt) = Local.from_local_datetime(&naive).earliest() {
            if dt > now {
                return dt;
            }
        }
    }
    now + Duration::minutes(1)
}

/// True si la tarea debe ejecutarse en este minuto y no se ejecutó ya.
pub fn is_due(sched: &Schedule, now: DateTime<Local>) -> bool {
    if !sched.enabled {
        return false;
    }
    if now.hour() as u8 != sched.hour.min(23) || now.minute() as u8 != sched.minute.min(59) {
        return false;
    }
    let weekday = now.weekday().num_days_from_monday() as u8;
    if !allowed_day(sched, weekday) {
        return false;
    }
    let current_minute = now.timestamp() / 60;
    sched
        .last_run
        .map(|last| last / 60 != current_minute)
        .unwrap_or(true)
}

pub fn countdown(target: DateTime<Local>, now: DateTime<Local>) -> String {
    let secs = (target - now).num_seconds().max(0);
    let days = secs / 86_400;
    let hours = (secs % 86_400) / 3_600;
    let mins = (secs % 3_600) / 60;
    if days > 0 {
        format!("en {days} d {hours} h")
    } else if hours > 0 {
        format!("en {hours} h {mins} min")
    } else {
        format!("en {mins} min")
    }
}

pub fn load_schedules(root: &Path) -> Vec<Schedule> {
    let Ok(text) = fs::read_to_string(root.join("schedules.json")) else {
        return Vec::new();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

pub fn save_schedules(root: &Path, schedules: &[Schedule]) -> io::Result<()> {
    fs::create_dir_all(root)?;
    let text = serde_json::to_string_pretty(schedules).unwrap_or_else(|_| "[]".to_string());
    fs::write(root.join("schedules.json"), text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn local(y: i32, m: u32, d: u32, h: u32, min: u32) -> DateTime<Local> {
        Local.from_local_datetime(&chrono::NaiveDate::from_ymd_opt(y, m, d).unwrap().and_hms_opt(h, min, 0).unwrap()).unwrap()
    }

    #[test]
    fn next_run_rolls_to_next_day_when_time_passed() {
        // 24 dic 2026 es jueves.
        let now = local(2026, 12, 24, 12, 0);
        let daily = Schedule::new(1, 1, ScheduleKind::Restart, 4, 0, vec![]);
        let next = next_run(&daily, now);
        assert_eq!(next, local(2026, 12, 25, 4, 0));
        assert_eq!(daily.days_label(), "Diario");

        let later_today = Schedule::new(2, 1, ScheduleKind::Backup, 18, 30, vec![]);
        assert_eq!(next_run(&later_today, now), local(2026, 12, 24, 18, 30));
    }

    #[test]
    fn next_run_respects_selected_weekdays() {
        // Jueves 12:00; solo lunes (0) y miércoles (2).
        let now = local(2026, 12, 24, 12, 0);
        let sched = Schedule::new(1, 1, ScheduleKind::Backup, 3, 0, vec![0, 2]);
        let next = next_run(&sched, now);
        assert_eq!(next.weekday().num_days_from_monday(), 0);
        assert_eq!(next, local(2026, 12, 28, 3, 0));
        assert_eq!(sched.days_label(), "Lun Mié");

        let weekdays = Schedule::new(2, 1, ScheduleKind::Backup, 3, 0, vec![0, 1, 2, 3, 4]);
        assert_eq!(weekdays.days_label(), "Lun–Vie");
    }

    #[test]
    fn is_due_only_in_matching_minute_and_once() {
        let now = local(2026, 12, 24, 4, 0);
        let mut sched = Schedule::new(1, 1, ScheduleKind::Restart, 4, 0, vec![]);
        assert!(is_due(&sched, now));
        assert!(!is_due(&sched, local(2026, 12, 24, 4, 1)));
        sched.enabled = false;
        assert!(!is_due(&sched, now));
        sched.enabled = true;
        sched.last_run = Some(now.timestamp());
        assert!(!is_due(&sched, now));
        sched.last_run = Some(now.timestamp() - 120);
        assert!(is_due(&sched, now));

        let monday_only = Schedule::new(2, 1, ScheduleKind::Backup, 4, 0, vec![0]);
        assert!(!is_due(&monday_only, now));
        assert!(is_due(&monday_only, local(2026, 12, 28, 4, 0)));
    }

    #[test]
    fn schedules_persist_as_json() {
        let dir = tempfile::tempdir().unwrap();
        assert!(load_schedules(dir.path()).is_empty());
        let list = vec![
            Schedule::new(1, 7, ScheduleKind::Backup, 3, 30, vec![0, 2]),
            Schedule::new(2, 7, ScheduleKind::Restart, 4, 0, vec![]),
        ];
        save_schedules(dir.path(), &list).unwrap();
        assert_eq!(load_schedules(dir.path()), list);
        std::fs::write(dir.path().join("schedules.json"), "no es json").unwrap();
        assert!(load_schedules(dir.path()).is_empty());
    }

    #[test]
    fn countdown_formats_hours_and_days() {
        let now = local(2026, 12, 24, 12, 0);
        assert_eq!(countdown(now + Duration::minutes(90), now), "en 1 h 30 min");
        assert_eq!(countdown(now + Duration::minutes(20), now), "en 20 min");
        assert_eq!(countdown(now + Duration::hours(30), now), "en 1 d 6 h");
    }
}
