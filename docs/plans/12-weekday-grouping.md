# Weekday grouping, averages and Full: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The Graphs page gains a Group by Date / Weekday choice, dashed average lines, periods limited from the first measurement to today, and a Full quick pick.

**Architecture:** One new read-only query gives the first measurement's time. `smoke_domain::graphs` gains the period limits and the weekday and average arithmetic (pure, unit-tested); `smoke-web` reads the two new address values and builds the Chart.js JSON as today.

**Tech Stack:** Rust, axum, askama, fluent, sqlx (SQLite and Postgres), vendored Chart.js 4.5.1. No new crate, no migration.

**Spec:** `docs/specs/2026-12-18-weekday-grouping-design.md`

## Global Constraints

- Date is the default grouping; with it, what the charts count does not change.
- Every period starts no earlier than the local day of the first measurement and ends no later than today.
- Full is not held to the two-year limit (decision #137); typed dates keep it.
- The room × hour table and the symptoms chart do not change with Group by.
- Every new translation key goes into `crates/web/locales/{en,it,tr}/main.ftl`; Italian and Turkish are drafts for native review, in the existing "tu"/"sen" tone.
- The CSP stays `'self'`: no inline scripts or styles.
- Each task ends with `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` and `biome ci .` passing.
- Commits end with `Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>`.
- Before Task 1: `git switch -c graphs-weekday`, then commit the spec and this plan.

## Review Focus

1. Nothing ever logged, or a period wholly before the first measurement or in the future: the page says nothing was logged, with no error (Task 2).
2. A weekday that does not occur in a short period: no bar, not 0 and not NaN (Task 4).
3. A period limited to one day: the average line is still visible (Task 3).
4. A guest's first measurement is their own, so another person's older data never widens their period or lowers their averages (Task 2).
5. Switching Both / Intensity / PM2.5 and By person / Everyone: each average line hides with its series and the intensity average shows in both line modes (Tasks 3 and 4).

---

### Task 1: The first measurement's time

**Files:**
- Modify: `crates/domain/src/repos.rs` (`EntryRepo`), `crates/storage-sqlite/src/entries.rs`, `crates/storage-postgres/src/entries.rs`, both crates' `.sqlx/`
- Test: `crates/storage-contract/src/entries.rs`, `crates/storage-contract/src/lib.rs`

**Interfaces:**
- Produces: `EntryRepo::first_observed_at(&self, user: Option<UserId>) -> impl Future<Output = StoreResult<Option<DateTime<Utc>>>> + Send`: the earliest `observed_at` of the entries that are not deleted, of `user` or of everyone for `None`.

- [ ] **Step 1: Write the failing contract test** `the_first_measurement_is_the_earliest_live_entry`, registered in `contract_tests!` next to `entries::entries_between_…`. Using `scene`, `add_report`, `add_entry` as the neighbouring test does:
  - empty store: `first_observed_at(None) == None`;
  - a report at `start() - 40 min`, a lone reading at `start() - 50 min`: the result is `start() - 50 min`;
  - an older report at `start() - 60 min` that is then deleted: still `start() - 50 min`;
  - `Some(scene.user.id)` gives the same; `Some(UserId(999_999))` gives `None`.
- [ ] **Step 2: Run** `cargo test -p smoke-storage-sqlite first_measurement`. Expected: does not compile, no method `first_observed_at`.
- [ ] **Step 3: Implement** in both backends: `SELECT observed_at FROM log_entries WHERE deleted_at IS NULL [AND user_id = $1] ORDER BY observed_at LIMIT 1`, one literal query for each case of `user`, converting as `entries_between` does.
- [ ] **Step 4: Regenerate query data** with `scripts/sqlx-prepare.sh`. It needs sqlx-cli 0.9 (not installed on this machine; install command in `README.md`) and `TEST_POSTGRES_URL` pointing at a local Postgres (Docker is available).
- [ ] **Step 5: Run** `cargo test --workspace` with `TEST_POSTGRES_URL` set. Expected: PASS on both backends.
- [ ] **Step 6: Commit** `feat(storage): read the first measurement's time`

### Task 2: Period limits and Full

**Files:**
- Modify: `crates/domain/src/graphs.rs`, `crates/web/src/routes/graphs/{mod.rs,filters.rs}`, locales
- Test: `crates/domain/src/graphs.rs`, `filters.rs`, `crates/web/tests/graphs.rs`

**Interfaces:**
- Consumes: `first_observed_at`.
- Produces:
  - `Period::within(self, first: NaiveDate, today: NaiveDate) -> Option<Period>`: the overlap with `first..=today`, `None` when empty.
  - `Period::full(first: NaiveDate, today: NaiveDate) -> Option<Period>`: `None` when `first > today`; ignores `MAX_DAYS`.
  - `filters::read(query, today, first: Option<NaiveDate>, people) -> Selection`; `Selection.period` stays the period asked for.

- [ ] **Step 1: Failing domain tests**

```rust
#[test]
fn a_period_is_limited_to_the_first_measurement_and_today() {
    let year = Period::year(date("2026-06-01"));
    let limited = year.within(date("2026-03-10"), date("2026-10-14")).unwrap();
    assert_eq!((limited.first_day(), limited.last_day()), (date("2026-03-10"), date("2026-10-14")));
    assert_eq!(year.within(date("2027-01-01"), date("2027-02-01")), None);
    assert_eq!(Period::month(date("2026-11-01")).within(date("2026-01-01"), date("2026-10-14")), None);
}

#[test]
fn full_has_no_two_year_limit() {
    let full = Period::full(date("2020-01-01"), date("2026-10-14")).unwrap();
    assert!(full.days() > Period::MAX_DAYS);
    assert_eq!(full.granularity(), Granularity::Week);
    assert_eq!(Period::full(date("2026-10-15"), date("2026-10-14")), None);
}
```

- [ ] **Step 2: Run** `cargo test -p smoke-domain graphs`. Expected: compile FAIL.
- [ ] **Step 3: Implement** the two functions. Run again: PASS.
- [ ] **Step 4: Failing web tests** in `tests/graphs.rs`:
  - `the_period_starts_at_the_first_measurement`: `household()`, `/graphs`: event labels run `"10/01"` to `"20/01"` (11), and `scales.x.min` is `2026-01-09T23:00:00Z`.
  - `full_covers_every_measurement`: a report at `2023-01-10T18:00:00Z`, one at `2026-01-10T18:00:00Z`, today `2026-01-20`; `/graphs?range=full`: `value="full" checked`, "Events per week", first label `"09/01"`, counts sum 2.
  - `a_period_outside_the_measurements_says_so`: `from=2025-01-01&to=2025-02-01` on `household()`, and `/graphs` and `?range=full` on an app with nothing logged: status 200, "Nothing was logged in this period.", no charts.
  - `a_guests_period_starts_at_their_own_first_measurement`: `household()` as guest: event labels start at `"12/01"`.
- [ ] **Step 5: Implement.** `filters.rs`: add `("full", "graphs-range-full")` to `RANGES`; `full` falls back to today alone when `first` is `None`. `mod.rs`: `first = first_observed_at(own_only.then_some(user.id))` mapped with `schedule.local_date`; `limited = selection.period.within(first, today)`. All charts use `limited`; when there is none, skip `entries_between` and render the empty page. Translations: `graphs-range-full = Full` / `Tutto` / `Tümü`.
- [ ] **Step 6: Update the existing tests** that assumed whole months or years: event count indices move so that 10 January is index 0 (guest: 12 January is index 0); `this_year_counts_events_per_week` now needs a measurement more than 62 days before today to stay weekly, so log one in the test and keep its assertions about weeks.
- [ ] **Step 7: Run** `cargo test --workspace`. Expected: PASS.
- [ ] **Step 8: Commit** `feat(graphs): limit periods to the measurements and add Full`

### Task 3: Average lines

**Files:**
- Modify: `crates/domain/src/graphs.rs`, `crates/web/src/routes/graphs/{mod.rs,charts.rs}`, `crates/web/static/js/series-switch.js`, locales
- Test: `crates/domain/src/graphs.rs`, `crates/web/tests/graphs.rs`

**Interfaces:**
- Produces:
  - `graphs::mean(values: impl IntoIterator<Item = f64>) -> Option<f64>`
  - `graphs::event_rate(reports: &[ReportView], period: Period, schedule: &DailySchedule) -> f64`: events in the period ÷ days, × 7 when the granularity is `Week`.
  - `charts::average_line(label: String, value: f64, points: Vec<Value>, token: &str) -> Value`: a dataset with `"type": "line"`, `"borderDash": [2, 3]`, `pointRadius` 0 (3 when there is a single point), `data` = `points`, and the label `tr.t1("graphs-average", "value", format!("{value:.1}"))` built by the caller.

- [ ] **Step 1: Failing domain tests**: `mean([]) == None`, `mean([2.0, 4.0]) == Some(3.0)`; with the module's `report` helper, two events in January 2026 give `event_rate == 2.0 / 31.0`, and two events in a 70-day weekly period give `0.2`.
- [ ] **Step 2: Implement**, run `cargo test -p smoke-domain graphs`: PASS.
- [ ] **Step 3: Failing web tests** `the_charts_show_their_averages` on `household()`:

| Chart | Appended datasets (label, value, group, token) |
|---|---|
| intensity | `Average 5.0` group `average`, token `muted`; `Average PM2.5 23.8` group `pm25`, token `amber`, axis `pm25` |
| events | `Average 0.2`, token `muted`; `plugins.legend.display` becomes true |
| areas (on the data of `symptoms_and_areas_are_compared`) | `Inside: average 7.0`, token `accent`; `Common areas: average 2.0`, token `amber` |

  Intensity averages are appended after `pm25`, so existing indices hold. The time chart's line has two points (start and end of the limited period); bar charts repeat the value once per label. Add a case with a one-day period asserting `pointRadius` 3.
- [ ] **Step 4: Implement.** No line where there is no value. Intensity: mean of every filtered report's intensity; PM2.5: mean of the filtered readings. Events: `event_rate`. Areas: mean of the plotted buckets that have a value, per area. In `series-switch.js`, a dataset of group `average` counts as a line in both By person and Everyone. New keys: `graphs-average = Average { $value }`, `graphs-average-pm25 = Average PM2.5 { $value }`, `graphs-average-of = { $name }: average { $value }`.
- [ ] **Step 5: Update** the existing `labels(...)` assertions for the appended datasets. Run `cargo test --workspace` and `biome ci .`: PASS.
- [ ] **Step 6: Commit** `feat(graphs): show averages on the charts`

### Task 4: Group by weekday

**Files:**
- Modify: `crates/domain/src/graphs.rs`, `crates/web/src/routes/graphs/{mod.rs,filters.rs,charts.rs}`, `crates/web/templates/graphs.html`, locales, `docs/DECISIONS.md`
- Test: `crates/domain/src/graphs.rs`, `filters.rs`, `crates/web/tests/graphs.rs`

**Interfaces:**
- Consumes: `mean`, `average_line`, the limited `Period`.
- Produces (arrays are Monday to Sunday):
  - `graphs::weekday_means(values: impl IntoIterator<Item = (NaiveDate, f64)>) -> [Option<f64>; 7]`
  - `graphs::events_by_weekday(reports, period: Period, schedule) -> [Option<f64>; 7]`: events ÷ occurrences of that weekday in the period; `None` for a weekday that does not occur.
  - `graphs::daily_area_levels(reports, rooms, schedule) -> BTreeMap<NaiveDate, AreaLevels>`, extracted from `area_levels`.
  - `filters::GroupBy { Date, Weekday }`, `Selection.group`, `FiltersView.groups: Vec<Choice<&'static str>>` with values `date`, `weekday`.

- [ ] **Step 1: Failing domain tests**: in the period 1–10 January 2026 (Thursday to Saturday), one event on Thursday the 1st gives `events_by_weekday[3] == Some(0.5)` (two Thursdays), `[0] == Some(0.0)`; in the period 1–2 January, `[0] == None`. `weekday_means` of (`2026-01-05`, 2.0), (`2026-01-12`, 4.0) is `Some(3.0)` on Monday and `None` elsewhere.
- [ ] **Step 2: Implement**, reusing the event-day logic of `events_per_bucket`. `cargo test -p smoke-domain graphs`: PASS.
- [ ] **Step 3: Failing web tests**:
  - filters: `group=weekday` reads `Weekday`; `group=junk` and no value read `Date`; the summary ends with "by weekday".
  - `weekday_view_averages_each_weekday` on `household()` (10 Jan is a Saturday, 12 Jan a Monday, period 10–20 Jan), `/graphs?group=weekday`: intensity is `"type": "bar"` with labels `Mon`…`Sun` and no `time` key; daniele's data has 3.0 at Saturday and null on Tuesday; events data has 0.5 at Monday and 0.5 at Saturday (two of each in the period); average lines still present; the heatmap rows and symptoms chart equal those of `/graphs`; headings are the weekday ones.
  - `/graphs` still has `value="date" checked` and the date headings.
- [ ] **Step 4: Implement.**
  - Template: a `segmented` control named `group`, legend `graphs-group`, in the filters form under the dates.
  - Weekday intensity chart: same datasets, `group`, `token` and `yAxisID` as the date view, as bars with 7 values; same `level` and `pm25` scales.
  - Events: no `"precision": 0`. Areas: mean of `daily_area_levels` values per weekday; its average line is that of all checked days.
  - Means are rounded to one decimal in the JSON; a `None` is `null`.
  - Intensity headings come through the existing `data-both`, `data-intensity`, `data-pm25` attributes, so `series-switch.js` needs no change.

| Key | English |
|---|---|
| `graphs-group` | Group by |
| `graphs-group-date` | Date |
| `graphs-group-weekday` | Weekday |
| `graphs-by-weekday` | by weekday |
| `graphs-weekday-mon` … `-sun` | Mon … Sun |
| `graphs-events-weekday` | Average events per weekday |
| `graphs-both-weekday` | Smell intensity and PM2.5 by weekday |
| `graphs-intensity-weekday` | Smell intensity by weekday |
| `graphs-pm25-weekday` | PM2.5 by weekday |
| `graphs-areas-weekday-hint` | Each bar is the average of each day's highest level on that weekday. |

  Keys looked up through a variable go into `graphs::keys()`.
- [ ] **Step 5: Record decision** #152 in `docs/DECISIONS.md` (Graphs: weekday grouping with averages, period limits, Full without the two-year cap; rejected: a separate weekday section, weekday totals).
- [ ] **Step 6: Run** all checks: PASS. Then start the app, open `/graphs` in a browser and check both groupings, every switch combination, and light and dark: no console or CSP errors.
- [ ] **Step 7: Commit** `feat(graphs): group by weekday`
