//! The Graphs screen (spec §9 screen 5, look-and-feel spec §7). The filters travel in the
//! address ([`filters`]); each chart is a `<canvas>` whose Chart.js configuration travels as
//! JSON in its `data-chart` attribute ([`charts`]), which `static/js/graphs.js` draws, so no
//! page carries an inline script. The room × hour heatmap is a plain table, coloured by CSS
//! classes. The numbers come from `smoke_domain::graphs`, over what the viewer may see: guests
//! get graphs of their own data only (spec §4).

mod charts;
mod filters;

use std::collections::HashMap;

use askama::Template;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::Response;
use chrono::NaiveDate;
use serde_json::json;
use smoke_domain::graphs::{
    AreaLevels, Granularity, area_levels, daily_area_levels, event_rate, events_by_weekday,
    events_per_bucket, events_per_day, intensity_lines, mean, room_hours, weekday_means,
};
use smoke_domain::permissions::{Action, can, can_see};
use smoke_domain::records::{reading_views, report_views};
use smoke_domain::repos::Store;
use smoke_domain::types::UserId;

use self::charts::{
    HeatRow, add_average, area_chart, bucket_labels, count_chart, heat_rows, intensity_chart,
    symptom_chart, weekday_counts, weekday_intensity_chart, weekday_labels, weekday_values,
};
use self::filters::{FiltersView, GroupBy};
use crate::auth::CurrentUser;
use crate::error::{AppError, page};
use crate::forms::QueryPairs;
use crate::header::{SignedIn, Tab};
use crate::i18n::Tr;
use crate::state::AppState;
use crate::time::SUPPORTED_YEARS;

#[derive(Template)]
#[template(path = "graphs.html")]
struct GraphsPage {
    tr: Tr,
    signed_in: Option<SignedIn>,
    filters: FiltersView,
    /// Guests see only their own data; the page says so.
    own_only: bool,
    empty: bool,
    intensity: String,
    /// The By person | Everyone switch: for those who see everyone, while no person is chosen.
    everyone: bool,
    /// The intensity heading for Both, Intensity and PM2.5.
    both_key: &'static str,
    intensity_key: &'static str,
    pm25_key: &'static str,
    areas_hint_key: &'static str,
    events_key: &'static str,
    events: String,
    hours: std::ops::Range<u8>,
    heatmap: Vec<HeatRow>,
    symptoms: Option<String>,
    areas: String,
}

pub(crate) async fn show<S: Store + Clone + 'static>(
    State(state): State<AppState<S>>,
    CurrentUser(user): CurrentUser,
    tr: Tr,
    QueryPairs(query): QueryPairs,
) -> Result<Response, AppError> {
    let now = state.clock.now();
    let schedule = &state.config.schedule;
    let actor = user.actor();
    let own_only = !can(&actor, Action::ViewAll, now);
    let users = state.store.users().await?;
    let people = (!own_only).then_some(users.as_slice());
    let today = schedule.local_date(now);
    // A mistyped year, such as 0026, must not stretch the graphs back over centuries: the same
    // floor as for typed dates.
    let floor = NaiveDate::from_ymd_opt(*SUPPORTED_YEARS.start(), 1, 1)
        .expect("the first supported year has a 1 January");
    let first = state
        .store
        .first_observed_at(own_only.then_some(user.id), schedule.day_span(floor).0)
        .await?
        .map(|at| schedule.local_date(at));
    let selection = filters::read(&query, today, first, people.unwrap_or_default());
    // Nothing is drawn outside the days from the first measurement to today.
    let limited = first.and_then(|first| selection.period.within(first, today));
    let (period, filter) = (limited.unwrap_or(selection.period), &selection.filter);
    let span = period.span(schedule);
    let rooms = state.store.rooms().await?;
    let symptoms = state.store.symptoms().await?;

    let entries = match limited {
        Some(_) => state.store.entries_between(span.0, span.1).await?,
        None => Vec::new(),
    };
    let visible = report_views(&entries)
        .into_iter()
        .filter(|r| can_see(&actor, r.user_id, now))
        .collect();
    let reports = filter.reports(visible, &rooms, schedule);
    let visible = reading_views(&entries)
        .into_iter()
        .filter(|r| can_see(&actor, r.user_id, now))
        .collect();
    let readings = filter.readings(visible, schedule);
    let names: HashMap<UserId, String> = users
        .iter()
        .map(|u| (u.id, u.username.to_string()))
        .collect();

    let lines = intensity_lines(&reports);
    let everyone = !own_only && filter.person.is_none();
    let (intensity, events, areas) = match selection.group {
        GroupBy::Date => {
            let labels = bucket_labels(tr, &period.buckets());
            let counts = events_per_bucket(&reports, period, schedule)
                .into_iter()
                .map(|(_, count)| count)
                .collect();
            let mut events =
                count_chart(tr.t("graphs-events-label"), labels.clone(), counts, false);
            add_average(
                tr,
                &mut events,
                event_rate(&reports, period, schedule),
                "muted",
            );
            let levels = area_levels(&reports, &rooms, period, schedule);
            let series = |pick: fn(&AreaLevels) -> Option<u8>| {
                levels.iter().map(|(_, l)| pick(l)).collect::<Vec<_>>()
            };
            let inside = series(|l| l.inside.map(|v| v.get()));
            let common = series(|l| l.common.map(|v| v.get()));
            let average =
                |values: &[Option<u8>]| mean(values.iter().flatten().copied().map(f64::from));
            let areas = area_chart(
                tr,
                labels,
                inside.iter().map(|v| json!(v)).collect(),
                common.iter().map(|v| json!(v)).collect(),
                [average(&inside), average(&common)],
            );
            let intensity =
                intensity_chart(tr, &lines, &names, &readings, everyone, period, schedule);
            (intensity, events, areas)
        }
        GroupBy::Weekday => {
            let counts = weekday_counts(events_by_weekday(&reports, period, schedule));
            let mut events = count_chart(
                tr.t("graphs-events-label"),
                weekday_labels(tr),
                counts,
                false,
            );
            // An average of events is rarely a whole number, so the axis may show decimals.
            if let Some(axis) = events["options"]["scales"]["y"].as_object_mut() {
                axis.remove("ticks");
            }
            add_average(
                tr,
                &mut events,
                events_per_day(&reports, period, schedule),
                "muted",
            );
            let days = daily_area_levels(&reports, &rooms, schedule);
            let series = |pick: fn(&AreaLevels) -> Option<u8>| {
                days.iter()
                    .filter_map(|(&day, l)| Some((day, f64::from(pick(l)?))))
                    .collect::<Vec<_>>()
            };
            let inside = series(|l| l.inside.map(|v| v.get()));
            let common = series(|l| l.common.map(|v| v.get()));
            let inside = weekday_means(inside);
            let common = weekday_means(common);
            let averages = [inside, common].map(|bars| mean(bars.into_iter().flatten()));
            let areas = area_chart(
                tr,
                weekday_labels(tr),
                weekday_values(inside),
                weekday_values(common),
                averages,
            );
            let intensity =
                weekday_intensity_chart(tr, &lines, &names, &readings, everyone, schedule);
            (intensity, events, areas)
        }
    };
    let weekday = selection.group == GroupBy::Weekday;
    let pick =
        |date: &'static str, by_weekday: &'static str| if weekday { by_weekday } else { date };
    page(
        StatusCode::OK,
        &GraphsPage {
            tr,
            signed_in: SignedIn::of(&user, now, Tab::Graphs),
            filters: filters::view(tr, &selection, &rooms, people),
            own_only,
            empty: reports.is_empty() && readings.is_empty(),
            intensity: intensity.to_string(),
            everyone,
            both_key: pick("graphs-series-both-title", "graphs-both-weekday"),
            intensity_key: pick("graphs-intensity", "graphs-intensity-weekday"),
            pm25_key: pick("graphs-series-pm25-title", "graphs-pm25-weekday"),
            areas_hint_key: pick("graphs-areas-hint", "graphs-areas-weekday-hint"),
            events_key: match (selection.group, period.granularity()) {
                (GroupBy::Weekday, _) => "graphs-events-weekday",
                (GroupBy::Date, Granularity::Day) => "graphs-events-day",
                (GroupBy::Date, Granularity::Week) => "graphs-events-week",
            },
            events: events.to_string(),
            hours: 0..24,
            heatmap: heat_rows(tr, room_hours(&reports, schedule), &rooms),
            symptoms: symptom_chart(tr, &reports, &symptoms).map(|chart| chart.to_string()),
            areas: areas.to_string(),
        },
    )
}

/// Every key passed to the template through a variable, for the translation tests.
#[cfg(test)]
pub(crate) fn keys() -> Vec<&'static str> {
    let mut keys = vec![
        "graphs-events-day",
        "graphs-events-week",
        "graphs-events-weekday",
        "graphs-series-both-title",
        "graphs-both-weekday",
        "graphs-intensity",
        "graphs-intensity-weekday",
        "graphs-series-pm25-title",
        "graphs-pm25-weekday",
        "graphs-areas-hint",
        "graphs-areas-weekday-hint",
    ];
    keys.extend(charts::WEEKDAYS);
    keys.extend(filters::keys());
    keys
}
