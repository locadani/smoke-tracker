# Graphs: group by weekday, and averages

## Intent

Add a second way to read the Graphs page: by day of the week. Also show the period's average on
the charts over time. Everything on the page today stays.

## Goals and non-goals

- Goal: a **Group by: Date / Weekday** choice with the filters. Date is the default.
- Goal: a dashed average line for the whole period.
- Goal: every period runs only from the first measurement to today.
- Goal: a **Full** quick pick that covers every measurement.
- Non-goals: trend or rolling averages, new charts, a migration.
- Anti-goals: changing what the date view counts; weekday totals that favour a weekday only
  because the period holds more of them.

## Approaches

- **A, a Group by choice (chosen).** The charts over time switch between dates and Monday to
  Sunday. The page stays the same length; one view is seen at a time.
- **B, an extra "By weekday" section.** Both views at once, but a much longer page on a phone.

## Behaviour

**Period limits.** Every period (quick picks and typed dates, in both views) starts no earlier
than the day of the first measurement and ends no later than today. The first measurement is the
earliest smell report or PM2.5 reading the viewer may see, whatever the other filters say, so a
guest's starts with their own. A period with nothing left inside these limits says that nothing
was logged.

**Full.** A quick pick (`range=full`) from the first measurement to today, counted per day or per
week by the same rule as other periods. It needs one new read-only query for the first
measurement's time, in both storage backends.

**Group by.** A GET parameter (`group=weekday`) like the other filters, so it can be bookmarked.
It works with all of them, and the filter summary names it.

**Weekday view.** Monday to Sunday, at any period length:

| Chart | Value per weekday |
|---|---|
| Events | events ÷ number of those weekdays in the limited period |
| Intensity and PM2.5 | average report level and average reading, as bars |
| Inside vs common | average of each day's highest level; days not checked are left out |

The Both / Intensity / PM2.5 and By person / Everyone switches keep working. The room × hour
table and the symptoms chart do not change.

**Average lines** (dashed, thin and faint, behind the data; value in the legend, following the filters):

| Chart | Line |
|---|---|
| Events | average per day, or per week when the chart counts weeks, over the limited period |
| Intensity and PM2.5 | average of all reports shown, and of all readings shown (right axis) |
| Inside vs common | one line per area: average of the plotted bars that have a value |

## Calls made here, not yet discussed

- The average lines appear in the weekday view too.
- Intensity gets one overall average, not one per person.
- Days with nothing logged after the first measurement count as zero events.
- Full is not held to the two-year limit (decision #137), so that it really shows everything.
  Typed dates keep the limit.
- A day means what it means on the current charts.
- Measurements dated before 2000, the floor for typed dates, are taken as mistyped and do not
  set where the periods start.

## Left to the builder

Code layout, how the lines are drawn in Chart.js, and translation wording (Italian and Turkish
are drafts for native review).
