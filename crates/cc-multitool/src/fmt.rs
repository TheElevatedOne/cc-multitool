//! Text for the command line.

use anyhow::{Context, Result};
use cc_multitool_core::{doctor::Level, install::Plan, prefs::shortened};
use chrono::{Local, NaiveDate, TimeZone};

/// What a plan is going to do.
pub fn plan(plan: &Plan) -> String {
    let mut out = String::new();
    for (heading, lines) in &plan.shown {
        out.push_str(&format!("{heading}:\n"));
        for line in lines {
            out.push_str(&format!("  {line}\n"));
        }
    }
    for note in &plan.notes {
        out.push_str(&format!("Note: {note}\n"));
    }
    out
}

pub fn level(level: Level) -> &'static str {
    match level {
        Level::Good => "ok   ",
        Level::Note => "note ",
        Level::Bad => "WRONG",
    }
}

pub fn one_line(text: &str, max: usize) -> String {
    shortened(&text.split_whitespace().collect::<Vec<_>>().join(" "), max)
}

pub fn day(at: i64) -> String {
    Local
        .timestamp_opt(at, 0)
        .single()
        .map(|t| t.format("%Y-%m-%d").to_string())
        .unwrap_or_default()
}

/// `2026-01-31`, or `30` for the last thirty days, in Unix seconds.
pub fn since(text: &str) -> Result<i64> {
    if let Ok(days) = text.parse::<i64>() {
        return Ok(cc_multitool_core::files::now() - days * 86_400);
    }
    let day: NaiveDate = text
        .parse()
        .with_context(|| format!("`{text}` is neither a day such as 2026-01-31 nor a number of days"))?;
    let start = day.and_hms_opt(0, 0, 0).context("no such time")?;
    Ok(Local
        .from_local_datetime(&start)
        .earliest()
        .context("no such time")?
        .timestamp())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_is_a_day_or_a_number_of_days() {
        assert_eq!(day(since("2026-01-31").unwrap()), "2026-01-31");
        assert!(since("2").unwrap() < since("1").unwrap());
        assert!(since("yesterday").is_err());
    }
}
