/**
 * Date and month helpers.
 *
 * The API groups records by month in UTC, so every conversion here is UTC too
 * -- otherwise a film watched late on the last day of a month could show a
 * different month than the one the backend filtered on.
 */

const MONTH_PATTERN = /^\d{4}-(0[1-9]|1[0-2])$/

/** `YYYY-MM` of the current (UTC) month. */
export function currentMonth(): string {
  return new Date().toISOString().slice(0, 7)
}

export function isValidMonth(value: string): boolean {
  return MONTH_PATTERN.test(value)
}

/** Move a `YYYY-MM` value by `delta` months. */
export function shiftMonth(value: string, delta: number): string {
  const year = Number(value.slice(0, 4))
  const month = Number(value.slice(5, 7))
  return new Date(Date.UTC(year, month - 1 + delta, 1)).toISOString().slice(0, 7)
}

/** Number of months from `from` to `to` (negative when `to` is earlier). */
export function monthsBetween(from: string, to: string): number {
  const fromYear = Number(from.slice(0, 4))
  const fromMonth = Number(from.slice(5, 7))
  const toYear = Number(to.slice(0, 4))
  const toMonth = Number(to.slice(5, 7))
  return (toYear - fromYear) * 12 + (toMonth - fromMonth)
}

/** `YYYY-MM` of a date (UTC). */
export function monthOf(date: Date): string {
  return date.toISOString().slice(0, 7)
}

/** Human label for a month, e.g. `January 2026`. */
export function formatMonth(value: string): string {
  const year = Number(value.slice(0, 4))
  const month = Number(value.slice(5, 7))
  return new Intl.DateTimeFormat(undefined, {
    month: 'long',
    year: 'numeric',
    timeZone: 'UTC',
  }).format(new Date(Date.UTC(year, month - 1, 1)))
}

/** Human date, e.g. `Mar 9, 2024`. */
export function formatDate(date: Date | undefined): string {
  if (!date) return '–'
  return new Intl.DateTimeFormat(undefined, {
    dateStyle: 'medium',
    timeZone: 'UTC',
  }).format(date)
}

/** `Date` -> value for `<input type="date">`. */
export function toDateInputValue(date: Date | undefined): string {
  return date ? date.toISOString().slice(0, 10) : ''
}

/** Value of `<input type="date">` -> `Date` (midnight UTC). */
export function fromDateInputValue(value: string): Date | undefined {
  return value ? new Date(`${value}T00:00:00.000Z`) : undefined
}
