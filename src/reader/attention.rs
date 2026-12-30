// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! Review windows are read-time hints. No scheduled work or profile writes.
use serde_json::{Value, json};

// Count civil days in the Gregorian calendar. Neither time zones nor the
// modification time of a file can move an explicit review date.
fn day(date: &str) -> Option<i32> {
    if !crate::memory::iso(date) {
        return None;
    }
    let mut y = date[..4].parse::<i32>().ok()?;
    let m = date[5..7].parse::<i32>().ok()?;
    let d = date[8..].parse::<i32>().ok()?;
    y -= i32::from(m <= 2);
    let march = (m + 9) % 12;
    Some(y * 365 + y / 4 - y / 100 + y / 400 + (153 * march + 2) / 5 + d)
}

pub(super) fn annotate(today: &str, report: &mut Value) {
    let Some(now) = day(today) else { return };
    for key in ["current", "follow_ups"] {
        for row in report[key].as_array_mut().into_iter().flatten() {
            let text = row["text"].as_str().unwrap_or_default();
            let mut markers = text.split(" · ").skip(1).filter_map(|s| {
                let (label, date) = s.split_once(' ')?;
                matches!(label, "review" | "due" | "plan").then_some((label, date))
            });
            if let Some((label, date)) = markers.next() {
                if let Some(at) = day(date).filter(|_| markers.next().is_none()) {
                    let signal = match (label, at <= now) {
                        ("due", true) => "deadline_due",
                        ("due", false) => "deadline_soon",
                        ("plan", true) => "planning_open",
                        ("plan", false) => "planning_soon",
                        (_, true) => "review_due",
                        (_, false) => "review_soon",
                    };
                    row["review_on"] = json!(date);
                    if at <= now + 7 {
                        row["attention"] = json!(signal);
                    }
                } else {
                    row["attention"] = json!("check_date");
                }
            } else if key == "follow_ups"
                && row["date"]
                    .as_str()
                    .and_then(day)
                    .is_some_and(|at| now - at >= 14)
            {
                row["attention"] = json!("check_status");
            }
        }
    }
}

// Return only the reason and a coordinate. Add it to one revision-bound
// guide, even when multiple documents have open questions.
pub(super) fn candidate(
    report: &Value,
    topic: Option<&str>,
) -> Option<((usize, bool, u64), Value)> {
    let mut best = None;
    for key in ["review", "follow_ups", "current"] {
        for row in report[key].as_array().into_iter().flatten() {
            let Some(line) = row["line"].as_u64() else {
                continue;
            };
            let relevant = topic.is_some_and(|q| super::focus::overlap(row, q) > 0);
            let reason = match key {
                "review" => "review_first",
                _ if row["attention"].is_string() => row["attention"].as_str().unwrap_or_default(),
                "current" if relevant && row["kind"] == "correction" => "changed",
                _ => continue,
            };
            let Some(rank) = [
                "review_first",
                "check_date",
                "deadline_due",
                "deadline_soon",
                "review_due",
                "planning_open",
                "changed",
                "review_soon",
                "planning_soon",
                "check_status",
            ]
            .iter()
            .position(|r| *r == reason) else {
                continue;
            };
            let score = (rank, !relevant, line);
            if best.as_ref().is_none_or(|(old, _)| score < *old) {
                best = Some((
                    score,
                    json!({"reason":reason,"line":line,"action_authorized":false}),
                ));
            }
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reader::focus::analyze;

    #[test]
    fn calendar_windows_are_explicit_and_closed_work_stays_quiet() {
        let r = analyze("2028-02-24", "Next: Check ink · review 2028-03-02\nNext: Ship · review 2028-03-03\n2028-02-10 Next: Check paper\nNext: Pack · review 2028-02-29\nDone: L4\nNext: Print · review 2028-02-30").unwrap();
        let rows = &r["follow_ups"];
        assert_eq!(rows[0]["attention"], "review_soon");
        assert!(rows[1].get("attention").is_none());
        assert_eq!(rows[2]["attention"], "check_status");
        assert_eq!(rows[3]["attention"], "check_date");
        assert_eq!(candidate(&r, None).unwrap().1["line"], 6);
        assert!(
            candidate(
                &analyze("2028-03-01", "Next: Check paper\nGoal: Print").unwrap(),
                None
            )
            .is_none()
        );
    }

    #[test]
    fn planning_windows_and_deadlines_do_not_come_from_ordinary_dates() {
        let r = analyze("2027-01-01","Goal: Bind · plan 2027-01-01\nNext: Print · due 2027-01-03\nNext: Check 2027-01-02\nNext: Ship · due 2027-01-06 · plan 2027-01-03").unwrap();
        assert_eq!(r["current"][0]["attention"], "planning_open");
        assert_eq!(r["follow_ups"][0]["attention"], "deadline_soon");
        assert!(r["follow_ups"][1].get("attention").is_none());
        assert_eq!(r["follow_ups"][2]["attention"], "check_date");
    }

    #[test]
    fn one_pointer_keeps_review_before_routine_work() {
        let r = analyze(
            "2027-01-01",
            "Next: Private text · review 2026-12-31\nGoal: Bind\nGoal: Publish",
        )
        .unwrap();
        assert_eq!(r["follow_ups"][0]["attention"], "review_due");
        assert_eq!(
            candidate(&r, Some("publish")).unwrap().1,
            json!({"reason":"review_first","line":3,"action_authorized":false})
        );
    }
}
