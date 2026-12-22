/**
 * Rating scale, shared with the backend through `MAX_RATING`.
 *
 * The backend validates `0..=MAX_RATING`; keeping the same variable on both
 * sides means the UI can never offer a value the API rejects.
 */

/** Highest rating (backend `MAX_RATING`, default 5). */
export const MAX_RATING = (() => {
  const value = Number.parseInt(import.meta.env.MAX_RATING ?? '', 10)
  return Number.isInteger(value) && value > 0 ? value : 5
})()

/** From this many stars on, a star select becomes a number input. */
export const MAX_STAR_SELECT = 7

/** Whether a compact star select still makes sense for the scale. */
export const USE_STAR_SELECT = MAX_RATING <= MAX_STAR_SELECT

/** All rating values, best first. */
export const RATING_VALUES = Array.from(
  { length: MAX_RATING + 1 },
  (_, index) => MAX_RATING - index,
)

/** Palette used for the rating buckets of the statistics chart. */
const PALETTE = [
  'var(--mu-contrast-background)',
  'var(--mu-error-background)',
  'var(--mu-warning-background)',
  'var(--mu-info-background)',
  'var(--mu-primary-background)',
  'var(--mu-success-background)',
  'var(--mu-accent-background)',
  'var(--mu-secondary-background)',
  'var(--mu-tertiary-background)',
  'var(--mu-pop-background)',
  'var(--mu-spark-background)',
]

/** Stable color for a rating bucket (cycles the palette). */
export function ratingColor(rating: number): string {
  return PALETTE[rating % PALETTE.length] ?? 'var(--mu-secondary-background)'
}
