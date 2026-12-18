//! The Chart.js configurations of the Graphs screen, as JSON, and the rows of the room × hour
//! table. Each takes series from `smoke_domain::graphs` and adds only labels and axes.

use std::collections::HashMap;

use chrono::{DateTime, Datelike, Months, NaiveDate, TimeDelta, Utc};
use serde_json::{Value, json};
use smoke_domain::graphs::{
    Granularity, Period, PersonLine, RoomHours, mean, symptom_counts, weekday_means,
};
use smoke_domain::records::{ReadingView, ReportView, Room, Symptom};
use smoke_domain::schedule::DailySchedule;
use smoke_domain::types::{Level, Locale, UserId};

use crate::i18n::Tr;
use crate::{labels, time};

/// The language tag `Intl.DateTimeFormat` gets, chosen so that dates come out day first as on
/// every other page (decision #95).
fn intl_locale(locale: Locale) -> &'static str {
    match locale {
        Locale::En => "en-GB",
        Locale::It => "it-IT",
        Locale::Tr => "tr-TR",
    }
}

/// Where the time axis puts its ticks, as milliseconds since the epoch: the local midnight of
/// each day of a period counted per day, or of each month's first day in one counted per week. Fixed steps of 24 hours would
/// drift an hour off midnight after a clock change.
fn tick_values(period: Period, schedule: &DailySchedule) -> Vec<i64> {
    let days: Vec<NaiveDate> = match period.granularity() {
        Granularity::Day => period.buckets(),
        Granularity::Week => {
            let month = period
                .first_day()
                .with_day(1)
                .expect("every month has a first day");
            std::iter::successors(Some(month), |&first| Some(first + Months::new(1)))
                .take_while(|&first| first <= period.last_day())
                .filter(|&first| first >= period.first_day())
                .collect()
        }
    };
    days.into_iter()
        .map(|day| schedule.day_span(day).0.timestamp_millis())
        .collect()
}

/// The weekdays' translation keys, Monday first.
pub(crate) const WEEKDAYS: [&str; 7] = [
    "graphs-weekday-mon",
    "graphs-weekday-tue",
    "graphs-weekday-wed",
    "graphs-weekday-thu",
    "graphs-weekday-fri",
    "graphs-weekday-sat",
    "graphs-weekday-sun",
];

/// The colour tokens of the people's lines, in turn (`static/js/graphs.js` reads each token's
/// value from the stylesheet, so dark mode and the palette live in one place).
const PERSON_TOKENS: [&str; 4] = ["accent", "series-2", "series-3", "series-4"];

fn points<'a>(levels: impl Iterator<Item = &'a (DateTime<Utc>, Level)>) -> Vec<Value> {
    levels
        .map(|(at, level)| json!({ "x": at.timestamp_millis(), "y": level.get() }))
        .collect()
}

/// A dashed flat line at an average, through `points`; `label` says its value. A single point
/// is drawn as a dot, since it makes no line.
fn average_line(label: String, points: Vec<Value>, token: &str) -> Value {
    let radius = if points.len() == 1 { 3 } else { 0 };
    json!({
        "type": "line",
        "label": label,
        "data": points,
        "borderDash": [2, 3],
        "pointRadius": radius,
        // Chart.js draws the highest order first, so the line lies behind the data.
        "order": 1,
        "borderWidth": 1,
        "average": true,
        "token": token,
    })
}

/// One decimal, as the averages are shown.
fn one_decimal(value: f64) -> String {
    format!("{value:.1}")
}

/// Adds to a chart with one value per label the line of their average, and shows the legend
/// that names it.
pub(crate) fn add_average(tr: Tr, chart: &mut Value, average: f64, token: &str) {
    let labels = chart["data"]["labels"].as_array().map_or(0, Vec::len);
    let label = tr.t1("graphs-average", "value", &one_decimal(average));
    let line = average_line(label, vec![json!(average); labels], token);
    if let Some(datasets) = chart["data"]["datasets"].as_array_mut() {
        datasets.push(line);
    }
    chart["options"]["plugins"]["legend"]["display"] = json!(true);
}

/// The datasets both intensity charts have, in this order: one per person ("person"), the same
/// reports as one ("everyone", hidden until the switch shows it, and left out when `everyone` is
/// false because a person is chosen) and the readings ("pm25"). `data` turns a series of levels
/// into the chart's points; `pm25` is the readings' points.
fn level_datasets(
    tr: Tr,
    lines: &[PersonLine],
    names: &HashMap<UserId, String>,
    everyone: bool,
    data: impl Fn(&[(DateTime<Utc>, Level)]) -> Vec<Value>,
    pm25: Option<Vec<Value>>,
) -> Vec<Value> {
    let mut datasets: Vec<Value> = lines
        .iter()
        .zip(PERSON_TOKENS.iter().cycle())
        .map(|(line, token)| {
            json!({
                "label": names.get(&line.user).map_or("", String::as_str),
                "data": data(&line.points),
                "yAxisID": "level",
                "group": "person",
                "token": token,
            })
        })
        .collect();
    if everyone && !lines.is_empty() {
        let mut all: Vec<_> = lines
            .iter()
            .flat_map(|line| &line.points)
            .copied()
            .collect();
        all.sort_by_key(|&(at, _)| at);
        datasets.push(json!({
            "label": tr.t("graphs-everyone"),
            "data": data(&all),
            "yAxisID": "level",
            "group": "everyone",
            "token": "accent",
            "hidden": true,
        }));
    }
    if let Some(points) = pm25 {
        datasets.push(json!({
            "label": tr.t("graphs-pm25"),
            "data": points,
            "yAxisID": "pm25",
            "borderDash": [6, 4],
            "group": "pm25",
            "token": "amber",
        }));
    }
    datasets
}

/// The average lines of an intensity chart, over the reports and readings shown; `flat` gives
/// the points of a line at one value.
fn level_averages(
    tr: Tr,
    lines: &[PersonLine],
    readings: &[ReadingView],
    flat: impl Fn(f64) -> Vec<Value>,
) -> Vec<Value> {
    let levels = lines
        .iter()
        .flat_map(|line| &line.points)
        .map(|(_, level)| f64::from(level.get()));
    let averages = [
        (mean(levels), "graphs-average", "level", "average", "muted"),
        (
            mean(readings.iter().map(|r| r.value.ugm3())),
            "graphs-average-pm25",
            "pm25",
            "pm25",
            "amber",
        ),
    ];
    averages
        .into_iter()
        .filter_map(|(average, key, axis, group, token)| {
            let average = average?;
            let label = tr.t1(key, "value", &one_decimal(average));
            let mut line = average_line(label, flat(average), token);
            line["yAxisID"] = json!(axis);
            line["group"] = json!(group);
            Some(line)
        })
        .collect()
}

/// The 0–10 axis and the PM2.5 axis of its own on the right.
fn level_scales(tr: Tr) -> Value {
    json!({
        "level": {
            "type": "linear",
            "position": "left",
            "min": 0,
            "max": 10,
            "title": { "display": true, "text": tr.t("rating-level") },
        },
        "pm25": {
            "type": "linear",
            "position": "right",
            "display": "auto",
            "beginAtZero": true,
            "grid": { "drawOnChartArea": false },
            "title": { "display": true, "text": tr.t("graphs-pm25") },
        },
    })
}

/// Intensity over time on the 0–10 axis and PM2.5 readings on their own axis (spec §9), with
/// their averages last. Each dataset names its `group` for the switches. The x axis is
/// milliseconds since the epoch.
pub(crate) fn intensity_chart(
    tr: Tr,
    lines: &[PersonLine],
    names: &HashMap<UserId, String>,
    readings: &[ReadingView],
    everyone: bool,
    period: Period,
    schedule: &DailySchedule,
) -> Value {
    let (from, to) = period.span(schedule);
    let last = to - TimeDelta::milliseconds(1);
    let pm25 = (!readings.is_empty()).then(|| {
        readings
            .iter()
            .map(|r| json!({ "x": r.observed_at.timestamp_millis(), "y": r.value.ugm3() }))
            .collect()
    });
    let mut datasets = level_datasets(tr, lines, names, everyone, |l| points(l.iter()), pm25);
    datasets.extend(level_averages(tr, lines, readings, |value| {
        [from, last]
            .map(|at| json!({ "x": at.timestamp_millis(), "y": value }))
            .to_vec()
    }));
    let mut scales = level_scales(tr);
    scales["x"] = json!({
        "type": "linear",
        "min": from.timestamp_millis(),
        "max": last.timestamp_millis(),
    });
    json!({
        "type": "line",
        "data": { "datasets": datasets },
        "options": { "scales": scales },
        "time": {
            "zone": schedule.tz().name(),
            "locale": intl_locale(tr.0),
            "ticks": tick_values(period, schedule),
        },
    })
}

/// Monday to Sunday, as the labels of the weekday charts.
pub(crate) fn weekday_labels(tr: Tr) -> Vec<String> {
    WEEKDAYS.iter().map(|key| tr.t(key)).collect()
}

/// Means as a weekday chart draws them: one decimal, `null` where there is none.
pub(crate) fn weekday_values(means: [Option<f64>; 7]) -> Vec<Value> {
    rounded(means, 10.0)
}

/// Events per weekday, with two decimals: they are small numbers, and one would show a weekday
/// with a few events as 0.
pub(crate) fn weekday_counts(counts: [Option<f64>; 7]) -> Vec<Value> {
    rounded(counts, 100.0)
}

fn rounded(values: [Option<f64>; 7], steps: f64) -> Vec<Value> {
    values
        .map(|value| json!(value.map(|value| (value * steps).round() / steps)))
        .to_vec()
}

/// The intensity chart grouped by weekday: the same datasets as bars, each weekday's mean.
pub(crate) fn weekday_intensity_chart(
    tr: Tr,
    lines: &[PersonLine],
    names: &HashMap<UserId, String>,
    readings: &[ReadingView],
    everyone: bool,
    schedule: &DailySchedule,
) -> Value {
    let levels = |points: &[(DateTime<Utc>, Level)]| {
        weekday_values(weekday_means(
            points
                .iter()
                .map(|&(at, level)| (schedule.local_date(at), f64::from(level.get()))),
        ))
    };
    let pm25 = (!readings.is_empty()).then(|| {
        weekday_values(weekday_means(
            readings
                .iter()
                .map(|r| (schedule.local_date(r.observed_at), r.value.ugm3())),
        ))
    });
    let mut datasets = level_datasets(tr, lines, names, everyone, levels, pm25);
    datasets.extend(level_averages(tr, lines, readings, |value| {
        vec![json!(value); WEEKDAYS.len()]
    }));
    json!({
        "type": "bar",
        "data": { "labels": weekday_labels(tr), "datasets": datasets },
        "options": { "scales": level_scales(tr) },
    })
}

/// The label under each bucket: its day, or a week's Monday, as day and month.
pub(crate) fn bucket_labels(tr: Tr, buckets: &[NaiveDate]) -> Vec<String> {
    buckets
        .iter()
        .map(|&day| time::day_month(tr.0, day))
        .collect()
}

/// A bar chart of whole numbers with no legend; `across` lays the bars along the y axis, for
/// long labels such as symptom names.
pub(crate) fn count_chart(
    label: String,
    labels: Vec<String>,
    counts: Vec<impl serde::Serialize>,
    across: bool,
) -> Value {
    let (index, value) = if across { ("y", "x") } else { ("x", "y") };
    json!({
        "type": "bar",
        "data": {
            "labels": labels,
            "datasets": [{ "label": label, "data": counts, "token": "accent" }],
        },
        "options": {
            "indexAxis": index,
            "scales": { value: { "beginAtZero": true, "ticks": { "precision": 0 } } },
            "plugins": { "legend": { "display": false } },
        },
    })
}

/// How often each symptom was reported, most frequent first, by its shown name.
pub(crate) fn symptom_chart(tr: Tr, reports: &[ReportView], symptoms: &[Symptom]) -> Option<Value> {
    let counts = symptom_counts(reports);
    if counts.is_empty() {
        return None;
    }
    let (names, counts) = counts
        .into_iter()
        .filter_map(|(id, count)| {
            let symptom = symptoms.iter().find(|s| s.id == id)?;
            Some((labels::symptom(tr, symptom), count))
        })
        .unzip();
    Some(count_chart(
        tr.t("graphs-symptoms-label"),
        names,
        counts,
        true,
    ))
}

/// Inside the home against common areas, side by side, one value per label and area. The
/// averages, inside then common, are drawn as lines.
pub(crate) fn area_chart(
    tr: Tr,
    labels: Vec<String>,
    inside: Vec<Value>,
    common: Vec<Value>,
    averages: [Option<f64>; 2],
) -> Value {
    let areas = [("log-inside", "accent"), ("log-common", "amber")];
    let mut datasets: Vec<Value> = areas
        .iter()
        .zip([inside, common])
        .map(|(&(key, token), data)| json!({ "label": tr.t(key), "data": data, "token": token }))
        .collect();
    for ((key, token), average) in areas.into_iter().zip(averages) {
        if let Some(average) = average {
            let label = tr.t2(
                "graphs-average-of",
                ("name", &tr.t(key)),
                ("value", &one_decimal(average)),
            );
            datasets.push(average_line(
                label,
                vec![json!(average); labels.len()],
                token,
            ));
        }
    }
    json!({
        "type": "bar",
        "data": { "labels": labels, "datasets": datasets },
        "options": {
            "scales": {
                "y": {
                    "min": 0,
                    "max": 10,
                    "title": { "display": true, "text": tr.t("rating-level") },
                },
            },
        },
    })
}

/// One cell of the heatmap: the room's average level at that hour, rounded, which also picks
/// the colour (`heat-0` to `heat-10`). `None` where nobody checked the room.
pub(crate) type HeatCell = Option<u8>;

pub(crate) struct HeatRow {
    pub(crate) room: String,
    pub(crate) cells: Vec<HeatCell>,
}

pub(crate) fn heat_rows(tr: Tr, rows: Vec<RoomHours>, rooms: &[Room]) -> Vec<HeatRow> {
    rows.into_iter()
        .filter_map(|row| {
            let room = rooms.iter().find(|r| r.id == row.room)?;
            Some(HeatRow {
                room: labels::room(tr, room),
                cells: row
                    .hours
                    .iter()
                    .map(|tally| tally.mean().map(|mean| mean.round() as u8))
                    .collect(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(s: &str) -> NaiveDate {
        s.parse().unwrap()
    }

    #[test]
    fn ticks_sit_on_local_midnights_across_a_clock_change() {
        let schedule = DailySchedule::new(chrono_tz::Europe::Rome, 4).unwrap();
        let ticks = tick_values(Period::month(date("2026-10-01")), &schedule);
        assert_eq!(ticks.len(), 31);
        let hour = 3_600_000;
        assert_eq!(ticks[24] - ticks[23], 24 * hour, "24 to 25 October");
        assert_eq!(
            ticks[25] - ticks[24],
            25 * hour,
            "the night of the 25th is an hour longer"
        );
        assert_eq!(ticks[26] - ticks[25], 24 * hour);
        let year = tick_values(Period::year(date("2026-01-01")), &schedule);
        assert_eq!(year.len(), 12);
        assert_eq!(
            year[0],
            schedule.year_span(date("2026-01-01")).0.timestamp_millis()
        );
    }

    #[test]
    fn weekly_ticks_sit_on_the_first_of_each_month_inside_the_period() {
        let schedule = DailySchedule::new(chrono_tz::Europe::Rome, 4).unwrap();
        let period = Period::new(date("2026-01-15"), date("2026-06-30")).unwrap();
        let ticks = tick_values(period, &schedule);
        assert_eq!(ticks.len(), 5, "February to June");
        assert_eq!(
            ticks[0],
            schedule.day_span(date("2026-02-01")).0.timestamp_millis()
        );
    }
}
