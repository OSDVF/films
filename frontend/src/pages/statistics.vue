<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'

import MonthPicker from '@/components/Common/MonthPicker.vue'
import { getStatistics } from '@/api/statistics'
import type { MonthlyStatistics, StatisticsResponse } from '@/gen/statistics'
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
      error.value = err instanceof Error ? err.message : 'unexpected error'
    } finally {
      loading.value = false
    }
  },
  { immediate: true },
)

/** Keep the current width of the range when one of its ends moves. */
const span = computed(() => monthsBetween(range.value.from, range.value.to))

function setFrom(value: string): void {
  void router.push({ query: { from: value, to: shiftMonth(value, span.value) } })
}

function setTo(value: string): void {
  void router.push({ query: { from: shiftMonth(value, -span.value), to: value } })
}

// --- chart -------------------------------------------------------------------

/** Colors for ratings 0..5, using the Mucss theme variables. */
const RATING_COLORS = [
  'var(--mu-contrast)',
  'var(--mu-error)',
  'var(--mu-warning)',
  'var(--mu-info)',
  'var(--mu-primary)',
  'var(--mu-success)',
]

const legend = RATING_COLORS.map((color, rating) => ({ rating, color })).reverse()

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
      color: RATING_COLORS[rating] ?? 'var(--mu-secondary)',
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
      <MonthPicker :month="range.from" @select="setFrom" />
    </div>
    <div class="col-12 col-md-6">
      <MonthPicker :month="range.to" @select="setTo" />
    </div>
  </div>

  <p v-if="loading"><span class="spinner"></span> Loading…</p>
  <div v-else-if="error" class="alert alert-error">
    <p>{{ error }}</p>
  </div>

  <template v-else-if="stats">
    <article>
      <header>
        <h2>Ratings per month</h2>
        <p>{{ stats.total }} films · average {{ stats.averageRating.toFixed(1) }}</p>
      </header>

      <p v-if="stats.total === 0"><em>No films in this range.</em></p>

      <div class="chart">
        <!-- Left axis: number of films, aligned with the bars. -->
        <div class="chart__axis" aria-hidden="true">
          <span class="chart__average"></span>
          <span class="chart__axis-ticks">
            <span v-for="(tick, index) in axisTicks" :key="index">{{ tick }}</span>
          </span>
          <span class="chart__label"></span>
        </div>

        <RouterLink
          v-for="(month, index) in stats.months"
          :key="month.month"
          :to="`/month/${month.month}`"
          class="chart__column"
          :aria-label="`${formatMonth(month.month)}: ${month.total} films`"
          :title="`${formatMonth(month.month)}: ${month.total} films`"
        >
          <small class="chart__average">{{
            month.total ? month.averageRating.toFixed(1) : '–'
          }}</small>
          <span class="chart__bar">
            <span
              v-for="segment in segments(month)"
              :key="segment.rating"
              class="chart__segment"
              :style="{ height: `${segment.height}%`, background: segment.color }"
              :title="`${segment.rating} ★: ${segment.count}`"
            />
          </span>
          <small class="chart__label">{{ monthLabel(month.month, index) }}</small>
        </RouterLink>
      </div>

      <ul class="legend">
        <li v-for="entry in legend" :key="entry.rating">
          <span class="legend__swatch" :style="{ background: entry.color }" />{{ entry.rating }} ★
        </li>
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
  display: flex;
  align-items: flex-end;
  gap: 0.4rem;
  padding: 0.5rem 0 0;
}

.chart__column {
  display: flex;
  flex: 1;
  flex-direction: column;
  align-items: center;
  gap: 0.3rem;
  text-decoration: none;
}

.chart__bar {
  display: flex;
  /* Rating 0 at the bottom, 5 at the top. */
  flex-direction: column-reverse;
  width: 100%;
  height: 14rem;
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

/* Left axis: same three rows as a bar column, so everything lines up. */
.chart__axis {
  display: flex;
  flex: 0 0 auto;
  flex-direction: column;
  align-items: flex-end;
  gap: 0.3rem;
}
.chart__axis-ticks {
  display: flex;
  flex-direction: column;
  justify-content: space-between;
  height: 14rem;
  padding-right: 0.35rem;
  border-right: 1px solid color-mix(in srgb, currentColor 25%, transparent);
  font-size: 0.75rem;
  font-variant-numeric: tabular-nums;
  line-height: 1;
}

.chart__average {
  min-height: 1.2em;
  font-variant-numeric: tabular-nums;
  line-height: 1.2;
}

.chart__label {
  min-height: 1.2em;
  line-height: 1.2;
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
</style>
