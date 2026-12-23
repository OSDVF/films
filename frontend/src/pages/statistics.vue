<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'

import ErrorAlert from '@/components/Common/ErrorAlert.vue'
import MonthPicker from '@/components/Common/MonthPicker.vue'
import { getStatistics } from '@/api/statistics'
import type { MonthlyStatistics, StatisticsResponse } from '@/gen/statistics'
import { errorMessage } from '@/utils/errors'
import { MAX_RATING, ratingColor } from '@/utils/rating'
import {
  currentMonth,
  formatMonth,
  isValidMonth,
  monthsBetween,
  shiftMonth,
} from '@/utils/datetime'

/**
 * The API accepts at most 12 months (inclusive) by default; the limit is
 * shared with the backend through `MAX_STATISTICS_MONTHS`.
 */
const MAX_MONTHS = (() => {
  const value = Number.parseInt(import.meta.env.MAX_STATISTICS_MONTHS ?? '', 10)
  return Number.isInteger(value) && value > 0 ? value : 12
})()

const route = useRoute()
const router = useRouter()
const today = currentMonth()

function monthParam(value: unknown): string | undefined {
  return typeof value === 'string' && isValidMonth(value) ? value : undefined
}

/** Clamp to at most 12 months, in chronological order. */
function normalizeRange(from: string, to: string): { from: string; to: string } {
  let start = from
  let end = to
  if (end < start) [start, end] = [end, start]
  if (monthsBetween(start, end) + 1 > MAX_MONTHS) start = shiftMonth(end, -(MAX_MONTHS - 1))
  return { from: start, to: end }
}

// Default: the last 12 months, ending with the current one.
const range = computed(() =>
  normalizeRange(
    monthParam(route.query.from) ?? shiftMonth(today, -(MAX_MONTHS - 1)),
    monthParam(route.query.to) ?? today,
  ),
)

const stats = ref<StatisticsResponse | null>(null)
const loading = ref(true)
const error = ref<string | null>(null)

watch(
  [() => range.value.from, () => range.value.to],
  async ([from, to]) => {
    loading.value = true
    error.value = null
    try {
      stats.value = await getStatistics({ from, to })
    } catch (err) {
      error.value = errorMessage(err)
    } finally {
      loading.value = false
    }
  },
  { immediate: true },
)

/**
 * Move one end of the range while keeping the other one: the range may be
 * shortened, and is only clamped when it would exceed `MAX_MONTHS`.
 */
function setFrom(value: string): void {
  const { to } = range.value
  if (value > to) {
    void router.push({ query: { from: value, to: value } })
  } else if (monthsBetween(value, to) + 1 > MAX_MONTHS) {
    void router.push({ query: { from: value, to: shiftMonth(value, MAX_MONTHS - 1) } })
  } else {
    void router.push({ query: { from: value, to } })
  }
}

function setTo(value: string): void {
  const { from } = range.value
  if (value < from) {
    void router.push({ query: { from: value, to: value } })
  } else if (monthsBetween(from, value) + 1 > MAX_MONTHS) {
    void router.push({ query: { from: shiftMonth(value, -(MAX_MONTHS - 1)), to: value } })
  } else {
    void router.push({ query: { from, to: value } })
  }
}

/** Move the whole range by `delta` months, keeping its width. */
function shift(delta: number): void {
  void router.push({
    query: {
      from: shiftMonth(range.value.from, delta),
      to: shiftMonth(range.value.to, delta),
    },
  })
}

// --- chart -------------------------------------------------------------------

const legend = Array.from(
  { length: MAX_RATING + 1 },
  (_, rating) => ({ rating, color: ratingColor(rating) }),
).reverse()

/** Tallest month, so all bars share one scale. */
const maxTotal = computed(() =>
  Math.max(1, ...(stats.value?.months.map((month) => month.total) ?? [0])),
)

/** Y-axis ticks, from the maximum down to 0. */
const axisTicks = computed(() => {
  const max = maxTotal.value
  // Few films: one tick per film.
  if (max <= 4) return Array.from({ length: max + 1 }, (_, index) => max - index)
  return Array.from({ length: 5 }, (_, index) => Math.round(max * (1 - index / 4)))
})

/** Right-axis ticks: the rating scale of the average line. */
const ratingTicks = Array.from({ length: MAX_RATING + 1 }, (_, index) => MAX_RATING - index)

/**
 * SVG path of the monthly average rating (0..MAX_RATING), one point per
 * non-empty month; months without films break the line.
 */
const averagePath = computed(() => {
  const months = stats.value?.months ?? []
  const width = months.length
  if (width === 0) return ''

  let path = ''
  let penDown = false
  months.forEach((month, index) => {
    if (month.total === 0) {
      penDown = false
      return
    }
    const x = ((index + 0.5) / width) * 100
    const y = 100 - (month.averageRating / MAX_RATING) * 100
    path += `${penDown ? 'L' : 'M'}${x.toFixed(2)} ${y.toFixed(2)} `
    penDown = true
  })
  return path.trim()
})

function segments(month: MonthlyStatistics): {
  rating: number
  count: number
  color: string
  height: number
}[] {
  return month.ratingHistogram
    .map((count, rating) => ({
      rating,
      count,
      color: ratingColor(rating),
    }))
    .filter((segment) => segment.count > 0)
    .map((segment) => ({ ...segment, height: (segment.count / maxTotal.value) * 100 }))
}

/** `Jan` plus the year on the first column and on every January. */
function monthLabel(value: string, index: number): string {
  const year = Number(value.slice(0, 4))
  const month = Number(value.slice(5, 7))
  const short = new Intl.DateTimeFormat(undefined, {
    month: 'short',
    timeZone: 'UTC',
  }).format(new Date(Date.UTC(year, month - 1, 1)))
  return index === 0 || month === 1 ? `${short} ${String(year).slice(2)}` : short
}
</script>

<template>
  <hgroup>
    <h1>Statistics</h1>
    <p>{{ formatMonth(range.from) }} – {{ formatMonth(range.to) }}</p>
  </hgroup>

  <p>Select months to query (max {{ MAX_MONTHS }})</p>
  <div class="row">
    <div class="col-12 col-md-6">
      <div role="group">
        <button
          type="button"
          class="secondary col-1"
          aria-label="Previous month"
          @click="shift(-1)"
        >
          <i-mdi-chevron-left />
        </button>
        <MonthPicker :month="range.from" @select="setFrom" />
      </div>
    </div>
    <div class="col-12 col-md-6">
      <div role="group">
        <MonthPicker :month="range.to" @select="setTo" />
        <button
          type="button"
          class="secondary col-1"
          aria-label="Next month"
          @click="shift(1)"
        >
          <i-mdi-chevron-right />
        </button>
      </div>
    </div>
  </div>

  <p v-if="loading"><span class="spinner"></span> Loading…</p>
  <ErrorAlert v-else-if="error" :message="error" @dismiss="error = null" />

  <template v-else-if="stats">
    <article>
      <header>
        <h2>Ratings per month</h2>
        <p>{{ stats.total }} films · average {{ stats.averageRating.toFixed(1) }}</p>
      </header>

      <p v-if="stats.total === 0"><em>No films in this range.</em></p>

      <div class="chart">
        <!-- Left axis: number of films, aligned with the bars. -->
        <div class="chart__axis" aria-hidden="true" title="Number of films">
          <span class="chart__average-row"><i-mdi-movie /></span>
          <span class="chart__axis-ticks">
            <span v-for="(tick, index) in axisTicks" :key="index">{{ tick }}</span>
          </span>
          <span class="chart__label"></span>
          <i-mdi-movie style="position: absolute" />
        </div>

        <div class="chart__plot">
          <RouterLink
            v-for="(month, index) in stats.months"
            :key="month.month"
            :to="`/month/${month.month}`"
            class="chart__column"
            :aria-label="`${formatMonth(month.month)}: ${month.total} films`"
            :title="`${formatMonth(month.month)}: ${month.total} films`"
          >
            <span class="chart__average-row">
              <small class="chart__average">{{
                month.total ? month.averageRating.toFixed(1) : '–'
              }}</small>
            </span>
            <span class="chart__bar">
              <span
                v-for="segment in segments(month)"
                :key="segment.rating"
                class="chart__segment"
                :style="{ height: `${segment.height}%`, background: segment.color }"
                :title="`${segment.rating} ★: ${segment.count}`"
              />
              <span
                v-if="month.total > 0"
                class="chart__point"
                :style="{ bottom: `${(month.averageRating / MAX_RATING) * 100}%` }"
                :title="`average ${month.averageRating.toFixed(1)}`"
              />
            </span>
            <small class="chart__label">{{ monthLabel(month.month, index) }}</small>
          </RouterLink>

          <!-- Average rating per month (0..5), on the same columns as the
               labels above the bars. Last so it paints above them. -->
          <svg
            class="chart__line"
            viewBox="0 0 100 100"
            preserveAspectRatio="none"
            aria-hidden="true"
          >
            <path :d="averagePath" vector-effect="non-scaling-stroke" />
          </svg>
        </div>

        <!-- Right axis: average rating, the scale of the trend line. -->
        <div class="chart__axis chart__axis--right" aria-hidden="true" title="Average rating">
          <span class="chart__average-row"><i-mdi-star /></span>
          <span class="chart__axis-ticks">
            <span v-for="tick in ratingTicks" :key="tick">{{ tick }}</span>
          </span>
          <span class="chart__label"></span>
        </div>
      </div>

      <ul class="legend">
        <li v-for="entry in legend" :key="entry.rating">
          <span class="legend__swatch" :style="{ background: entry.color }" />{{ entry.rating }} ★
        </li>
        <li><span class="legend__line" />average</li>
      </ul>
    </article>

    <table class="table-striped table-hover">
      <thead>
        <tr>
          <th>Month</th>
          <th>Films</th>
          <th>Average</th>
        </tr>
      </thead>
      <tbody>
        <tr v-for="month in [...stats.months].reverse()" :key="month.month">
          <td>
            <RouterLink :to="`/month/${month.month}`">{{ formatMonth(month.month) }}</RouterLink>
          </td>
          <td>{{ month.total }}</td>
          <td>{{ month.total ? month.averageRating.toFixed(1) : '–' }}</td>
        </tr>
      </tbody>
    </table>
  </template>
</template>

<style lang="scss">
.chart {
  --chart-gap: 0.3rem;
  --chart-row: 1.1rem;
  --chart-bar: 14rem;

  display: flex;
  align-items: flex-end;
  gap: 0.4rem;
  padding: 0.5rem 0 0;
}

/* Bars only: the plot is what the average line overlays. */
.chart__plot {
  position: relative;
  display: flex;
  flex: 1;
}

.chart__column {
  display: flex;
  flex: 1;
  min-width: 0;
  flex-direction: column;
  align-items: center;
  gap: var(--chart-gap);
  text-decoration: none;
}

.chart__bar {
  position: relative;
  display: flex;
  /* Rating 0 at the bottom, 5 at the top. */
  flex-direction: column-reverse;
  width: calc(100% - 0.35rem);
  height: var(--chart-bar);
  overflow: hidden;
  border-radius: 0.25rem;
  background: color-mix(in srgb, currentColor 8%, transparent);
}
.chart__column:hover .chart__bar,
.chart__column:focus-visible .chart__bar {
  outline: 2px solid var(--mu-primary);
}
.chart__segment {
  width: 100%;
}
/* Marker of the month's average on the trend line. */
.chart__point {
  position: absolute;
  left: 50%;
  width: 0.45rem;
  height: 0.45rem;
  border-radius: 50%;
  background: var(--mu-accent);
  transform: translate(-50%, 50%);
}

/* Average-rating trend line: 0..5 mapped onto the bar area. */
.chart__line {
  position: absolute;
  top: calc(var(--chart-row) + var(--chart-gap));
  left: 0;
  width: 100%;
  height: var(--chart-bar);
  overflow: visible;
  pointer-events: none;

  path {
    fill: none;
    stroke: var(--mu-accent);
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
}

/* Left axis: same three rows as a bar column, so everything lines up. */
.chart__axis {
  display: flex;
  flex: 0 0 auto;
  flex-direction: column;
  align-items: flex-end;
  gap: var(--chart-gap);
}
.chart__axis-ticks {
  display: flex;
  flex-direction: column;
  justify-content: space-between;
  height: var(--chart-bar);
  padding-right: 0.35rem;
  border-right: 1px solid color-mix(in srgb, currentColor 25%, transparent);
  font-size: 0.75rem;
  font-variant-numeric: tabular-nums;
  line-height: 1;
}

/* Right axis mirrors the left one, in the trend line's color. */
.chart__axis--right {
  align-items: flex-start;
  color: var(--mu-accent);

  .chart__axis-ticks {
    padding-right: 0;
    padding-left: 0.35rem;
    border-right: none;
    border-left: 1px solid color-mix(in srgb, currentColor 25%, transparent);
  }
}

.chart__average-row {
  display: flex;
  align-items: center;
  justify-content: center;
  height: var(--chart-row);
}
.chart__average {
  font-variant-numeric: tabular-nums;
  line-height: 1;
}

.chart__label {
  height: var(--chart-row);
  line-height: var(--chart-row);
  white-space: nowrap;
}

.legend {
  display: flex;
  flex-wrap: wrap;
  gap: 0.75rem;
  padding: 0;
  li {
    list-style: none;
  }
}

.legend__swatch {
  display: inline-block;
  width: 0.8rem;
  height: 0.8rem;
  margin-right: 0.25rem;
  border-radius: 50%;
  vertical-align: middle;
}

.legend__line {
  display: inline-block;
  width: 1.2rem;
  height: 2px;
  margin-right: 0.25rem;
  background: var(--mu-accent);
  vertical-align: middle;
}
</style>
