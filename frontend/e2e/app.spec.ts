import { expect, test, type Locator } from '@playwright/test'

import { currentMonth, isValidMonth, shiftMonth } from '../src/utils/datetime.js'
import {
  deleteBytes,
  errorBytes,
  film,
  fulfillProto,
  listBytes,
  loginBytes,
  mockApi,
  monthly,
  recordBytes,
  statisticsBytes,
} from './api-mock.js'

test.describe('dashboard', () => {
  test('shows totals, month histogram and recent records', async ({ page }) => {
    const records = [
      film({ id: 1, name: 'Blade Runner 2049', rating: 5 }),
      film({ id: 2, name: 'Dune', rating: 4 }),
    ]
    await mockApi(page, {
      'GET /record': (route) => fulfillProto(route, listBytes(records, 42, 1, 5)),
      'GET /statistics': (route) =>
        fulfillProto(
          route,
          statisticsBytes([
            monthly({ total: 4, averageRating: 3.5, ratingHistogram: [1, 0, 0, 2, 0, 1] }),
          ]),
        ),
    })

    await page.goto('/')

    await expect(page.getByRole('heading', { name: 'Dashboard' })).toBeVisible()
    await expect(page.getByRole('button', { name: 'New record' })).toBeVisible()
    await expect(page.getByText('42 films watched')).toBeVisible()
    await expect(page.getByText('4 films this month')).toBeVisible()
    await expect(page.getByText('Average rating: 3.5')).toBeVisible()
    await expect(page.getByRole('link', { name: 'Blade Runner 2049' })).toBeVisible()
    await expect(page.getByRole('link', { name: 'Dune' })).toBeVisible()
    // One bar per rating bucket.
    await expect(page.locator('progress')).toHaveCount(6)
  })
})

test.describe('records list', () => {
  test('dismissing an error restores the list', async ({ page }) => {
    await mockApi(page, {
      'GET /record': (route) => fulfillProto(route, errorBytes('boom'), 500),
    })

    await page.goto('/list/1')
    await expect(page.locator('.alert')).toContainText('boom')

    await page.getByRole('button', { name: 'Close' }).click()
    await expect(page.locator('.alert')).toHaveCount(0)
    // Back to the normal (empty) list, with its create row.
    await expect(page.getByRole('button', { name: 'Add record' })).toBeVisible()
  })

  test('navigates with the arrows and the page picker', async ({ page }) => {
    await mockApi(page, {
      'GET /record': (route, url) => {
        const target = Number(url.searchParams.get('page') ?? '1')
        return fulfillProto(
          route,
          listBytes([film({ id: target, name: `Film page ${target}` })], 25, target),
        )
      },
    })

    await page.goto('/list/1')
    await expect(page.getByText('25 films recorded')).toBeVisible()
    await expect(page.getByRole('link', { name: 'Film page 1' })).toBeVisible()

    await page.getByRole('link', { name: 'Next »' }).click()
    await expect(page).toHaveURL(/\/list\/2$/)
    await expect(page.getByRole('link', { name: 'Film page 2' })).toBeVisible()

    await page.locator('summary').click()
    await page.getByLabel('Jump to page').fill('1')
    await page.getByRole('button', { name: 'Go' }).click()
    await expect(page).toHaveURL(/\/list\/1$/)
  })
})

test.describe('month page', () => {
  test('lists a month and the picker navigates to another month', async ({ page }) => {
    await mockApi(page, {
      'GET /record': (route, url) => {
        const month = url.searchParams.get('month')
        return fulfillProto(route, listBytes([film({ id: 1, name: `Film in ${month}` })], 1))
      },
    })

    await page.goto('/month/2026-01')
    await expect(page.getByRole('heading', { name: 'January 2026' })).toBeVisible()
    await expect(page.getByRole('link', { name: 'Film in 2026-01' })).toBeVisible()
    await expect(page.getByRole('link', { name: /December 2025/ })).toBeVisible()

    await page.locator('summary').click()
    await page.getByRole('combobox', { name: 'Month' }).selectOption({ label: 'March' })
    await page.getByLabel('Year').fill('2025')
    await page.getByRole('button', { name: 'Go' }).click()

    await expect(page).toHaveURL(/\/month\/2025-03$/)
    await expect(page.getByRole('heading', { name: 'March 2025' })).toBeVisible()
  })
})

  test('drops a row from the month list when its date leaves the month', async ({ page }) => {
    let record = film({ id: 5, name: 'Dune', date: new Date('2026-01-10T12:00:00Z'), version: 1 })
    await mockApi(page, {
      'GET /record': (route) => fulfillProto(route, listBytes([record], 1)),
      'PATCH /record/5': (route) => {
        record = film({
          ...record,
          date: new Date('2026-02-10T12:00:00Z'),
          version: record.version + 1,
        })
        return fulfillProto(route, recordBytes(record))
      },
    })

    await page.goto('/month/2026-01')
    await expect(page.getByRole('link', { name: 'Dune' })).toBeVisible()
    await expect(page.getByText('1 films watched')).toBeVisible()

    const row = page.getByRole('row', { name: /Dune/ })
    await row.hover()
    await row.getByRole('button', { name: 'Edit watched date' }).click()
    await row.getByLabel('watched date').fill('2026-02-10')
    await row.getByRole('button', { name: 'Save' }).click()

    // The record moved to February, so it leaves the January list.
    await expect(page.getByRole('link', { name: 'Dune' })).toHaveCount(0)
    await expect(page.getByText('0 films watched')).toBeVisible()
  })

test.describe('record page', () => {
  test('shows a record and edits it through the PUT page', async ({ page }) => {
    let record = film({ id: 7, name: 'Arrival', rating: 4, description: 'First contact.' })
    await mockApi(page, {
      'GET /record/7': (route) => fulfillProto(route, recordBytes(record)),
      'PUT /record/7': (route) => {
        record = film({
          ...record,
          name: 'Arrival (edited)',
          rating: 5,
          description: 'Updated notes.',
          version: record.version + 1,
        })
        return fulfillProto(route, recordBytes(record))
      },
    })

    await page.goto('/7')
    await expect(page.getByRole('heading', { name: 'Arrival' })).toBeVisible()
    await expect(page.getByText('First contact.')).toBeVisible()

    await page.getByRole('button', { name: 'Edit' }).click()
    await expect(page).toHaveURL(/\/7\/edit$/)

    await page.locator('input[name="name"]').fill('Arrival (edited)')
    await page.locator('select[name="rating"]').selectOption('5')
    await page.locator('textarea[name="description"]').fill('Updated notes.')
    await page.getByRole('button', { name: 'Save' }).click()

    await expect(page).toHaveURL(/\/7$/)
    await expect(page.getByRole('button', { name: 'Arrival (edited)' })).toBeVisible()
    await expect(page.getByText('Updated notes.')).toBeVisible()
  })

  test('edits a field in place on the record page', async ({ page }) => {
    let record = film({ id: 7, name: 'Arrival', rating: 4, version: 1 })
    await mockApi(page, {
      'GET /record/7': (route) => fulfillProto(route, recordBytes(record)),
      'PATCH /record/7': (route) => {
        record = film({ ...record, name: 'Arrival (in place)', version: record.version + 1 })
        return fulfillProto(route, recordBytes(record))
      },
    })

    await page.goto('/7')
    await page.getByRole('button', { name: 'Arrival' }).click()
    await page.getByRole('textbox', { name: 'title' }).fill('Arrival (in place)')
    await page.getByRole('button', { name: 'Save' }).click()

    await expect(page.getByRole('button', { name: 'Arrival (in place)' })).toBeVisible()
  })

  test('edits a list row in place with the pencil', async ({ page }) => {
    let record = film({ id: 5, name: 'Dune', rating: 5, version: 1 })
    await mockApi(page, {
      'GET /record': (route) => fulfillProto(route, listBytes([record], 1)),
      'PATCH /record/5': (route) => {
        record = film({ ...record, rating: 2, version: record.version + 1 })
        return fulfillProto(route, recordBytes(record))
      },
    })

    await page.goto('/list/1')
    const row = page.getByRole('row', { name: /Dune/ })
    await row.hover()
    await row.getByRole('button', { name: 'Edit rating' }).click()
    await row.getByRole('combobox', { name: 'rating' }).selectOption('2')
    await row.getByRole('button', { name: 'Save' }).click()

    await expect(row.getByLabel('Rating 2 of 5')).toBeVisible()
  })

  test('creates a record from the list page', async ({ page }) => {
    const created = film({ id: 9, name: 'New Film', rating: 4, version: 1 })
    await mockApi(page, {
      'GET /record': (route) => fulfillProto(route, listBytes([], 0)),
      'POST /record': (route) => fulfillProto(route, recordBytes(created)),
      'GET /record/9': (route) => fulfillProto(route, recordBytes(created)),
    })

    await page.goto('/list/1')
    // Even an empty list offers the create row.
    await page.getByRole('button', { name: 'Add record' }).click()
    await expect(page).toHaveURL(/\/create$/)

    await page.locator('input[name="name"]').fill('New Film')
    await page.locator('input[name="date"]').fill('2026-01-15')
    await page.locator('select[name="rating"]').selectOption('4')
    await page.getByRole('button', { name: 'Create' }).click()

    await expect(page).toHaveURL(/\/9$/)
    await expect(page.getByRole('button', { name: 'New Film' })).toBeVisible()
  })

  test('prefills the date when creating from a month', async ({ page }) => {
    const month = shiftMonth(currentMonth(), -2)
    await mockApi(page, {
      'GET /record': (route) => fulfillProto(route, listBytes([], 0)),
    })

    await page.goto(`/month/${month}`)
    await page.getByRole('button', { name: 'Add record' }).click()

    await expect(page).toHaveURL(new RegExp(`/create\\?month=${month}$`))
    const date = page.locator('input[name="date"]')
    await expect(date).toHaveValue(`${month}-01`)
    // The date picker is focused on first view.
    await expect(date).toBeFocused()
  })

  test('deletes a record after confirmation in the modal', async ({ page }) => {
    await mockApi(page, {
      'GET /record/3': (route) =>
        fulfillProto(route, recordBytes(film({ id: 3, name: 'Old Film' }))),
      'DELETE /record/3': (route) => fulfillProto(route, deleteBytes()),
      'GET /record': (route) => fulfillProto(route, listBytes([], 0)),
    })

    await page.goto('/3')
    await page.getByRole('button', { name: 'Delete' }).click()

    const dialog = page.getByRole('dialog')
    await expect(dialog).toBeVisible()

    // Cancelling keeps the record.
    await dialog.getByRole('button', { name: 'Cancel' }).click()
    await expect(dialog).toBeHidden()
    await expect(page).toHaveURL(/\/3$/)

    // Confirming deletes it and goes back to the list.
    await page.getByRole('button', { name: 'Delete' }).click()
    await dialog.getByRole('button', { name: 'Delete' }).click()
    await expect(page).toHaveURL(/\/list\/1$/)
  })

  test('shows not found for an unknown record', async ({ page }) => {
    await mockApi(page, {
      'GET /record/999': (route) =>
        fulfillProto(route, errorBytes('record 999 does not exist'), 404),
    })

    await page.goto('/999')
    await expect(page.getByText('Record not found.')).toBeVisible()
  })
})

test.describe('statistics page', () => {
  test('shows the last 12 months by default and links each month', async ({ page }) => {
    const requests: URL[] = []
    await mockApi(page, {
      'GET /statistics': (route, url) => {
        requests.push(url)
        const from = url.searchParams.get('from') ?? ''
        const to = url.searchParams.get('to') ?? ''
        const months = []
        if (isValidMonth(from) && isValidMonth(to)) {
          for (let value = from; value <= to; value = shiftMonth(value, 1)) {
            const rated = value === from
            months.push(
              monthly({
                month: value,
                total: rated ? 3 : 0,
                ratingHistogram: rated ? [0, 0, 0, 1, 0, 2] : [0, 0, 0, 0, 0, 0],
                averageRating: rated ? 14 / 3 : 0,
              }),
            )
          }
        }
        return fulfillProto(route, statisticsBytes(months))
      },
      'GET /record': (route) => fulfillProto(route, listBytes([], 0)),
    })

    await page.goto('/statistics')
    await expect(page.getByRole('heading', { name: 'Statistics' })).toBeVisible()

    // Default range: the 12 months ending with the current one.
    expect(requests).toHaveLength(1)
    const url = requests[0]!
    expect(url.searchParams.get('to')).toBe(currentMonth())
    expect(url.searchParams.get('from')).toBe(shiftMonth(currentMonth(), -11))

    // One column per month; two stacked segments for the rated month
    // (ratings 3 and 5).
    await expect(page.locator('.chart__column')).toHaveCount(12)
    await expect(page.locator('.chart__segment')).toHaveCount(2)

    // Average above the bar and the film-count axis on the left.
    await expect(page.locator('.chart__average').filter({ hasText: '4.7' })).toBeVisible()
    // The average trend line has a point for the rated month.
    await expect(page.locator('.chart__line path')).toHaveAttribute('d', /^M/)
    await expect(page.locator('.chart__point')).toHaveCount(1)
    // Highest month has 3 films, so the count axis ticks are 3, 2, 1, 0.
    const countAxis = page.locator('.chart__axis').first().locator('.chart__axis-ticks > *')
    await expect(countAxis).toHaveCount(4)
    await expect(countAxis.first()).toHaveText('3')
    await expect(countAxis.last()).toHaveText('0')

    // The right axis is the 0..5 rating scale.
    const ratingAxis = page.locator('.chart__axis').last().locator('.chart__axis-ticks > *')
    await expect(ratingAxis).toHaveCount(6)
    await expect(ratingAxis.first()).toHaveText('5')
    await expect(ratingAxis.last()).toHaveText('0')

    // Clicking a column opens that month's page.
    await page.locator('.chart__column').first().click()
    await expect(page).toHaveURL(new RegExp(`/month/${url.searchParams.get('from')}$`))
  })

  test('moving one end keeps the other and allows a shorter range', async ({ page }) => {
    const requests: URL[] = []
    await mockApi(page, {
      'GET /statistics': (route, url) => {
        requests.push(url)
        return fulfillProto(route, statisticsBytes([]))
      },
    })

    await page.goto('/statistics')
    await expect(page.getByText('No films in this range.')).toBeVisible()

    const current = currentMonth()
    const fromPicker = page.locator('details').nth(0)
    const toPicker = page.locator('details').nth(1)

    async function pick(picker: Locator, value: string): Promise<void> {
      const year = Number(value.slice(0, 4))
      const month = Number(value.slice(5, 7))
      await picker.locator('summary').click()
      await picker.getByRole('combobox', { name: 'Month' }).selectOption(String(month))
      await picker.getByLabel('Year').fill(String(year))
      await picker.getByRole('button', { name: 'Go' }).click()
    }

    // Shrink from the end: the beginning stays.
    const shorterTo = shiftMonth(current, -2)
    await pick(toPicker, shorterTo)
    let last = requests.at(-1)!
    expect(last.searchParams.get('from')).toBe(shiftMonth(current, -11))
    expect(last.searchParams.get('to')).toBe(shorterTo)

    // Shrink from the beginning: the end stays.
    const shorterFrom = shiftMonth(current, -5)
    await pick(fromPicker, shorterFrom)
    last = requests.at(-1)!
    expect(last.searchParams.get('from')).toBe(shorterFrom)
    expect(last.searchParams.get('to')).toBe(shorterTo)

    // Growing past 12 months clamps the other end.
    await pick(fromPicker, shiftMonth(current, -20))
    last = requests.at(-1)!
    expect(last.searchParams.get('from')).toBe(shiftMonth(current, -20))
    expect(last.searchParams.get('to')).toBe(shiftMonth(current, -9))

    // Prev/next shift the whole range by a month, keeping its width.
    await page.getByRole('button', { name: 'Next month' }).click()
    await expect
      .poll(() => requests.at(-1)?.searchParams.get('from'))
      .toBe(shiftMonth(current, -19))
    expect(requests.at(-1)!.searchParams.get('to')).toBe(shiftMonth(current, -8))

    await page.getByRole('button', { name: 'Previous month' }).click()
    await expect
      .poll(() => requests.at(-1)?.searchParams.get('from'))
      .toBe(shiftMonth(current, -20))
    expect(requests.at(-1)!.searchParams.get('to')).toBe(shiftMonth(current, -9))
  })
})

test.describe('authentication', () => {
  test('logs in and lands on the dashboard', async ({ page }) => {
    await mockApi(page, {
      'POST /auth/login': (route) => fulfillProto(route, loginBytes()),
      'GET /record': (route) => fulfillProto(route, listBytes([film()], 1, 1, 5)),
      'GET /statistics': (route) => fulfillProto(route, statisticsBytes([monthly()])),
    })

    await page.goto('/login')
    await page.locator('input[name="login"]').fill('admin')
    await page.locator('input[name="password"]').fill('secret')
    await page.getByRole('button', { name: 'Log in' }).click()

    await expect(page).toHaveURL(/\/$/)
    await expect(page.getByRole('heading', { name: 'Dashboard' })).toBeVisible()
  })

  test('shows the error when login fails', async ({ page }) => {
    await mockApi(page, {
      'POST /auth/login': (route) =>
        fulfillProto(route, errorBytes('invalid login or password'), 401),
    })

    await page.goto('/login')
    await page.locator('input[name="login"]').fill('admin')
    await page.locator('input[name="password"]').fill('wrong')
    await page.getByRole('button', { name: 'Log in' }).click()

    await expect(page.locator('.alert')).toContainText('invalid login or password')
    await expect(page).toHaveURL(/\/login$/)
  })

  test('redirects to login when the API answers 401', async ({ page }) => {
    await mockApi(page, {
      'GET /record': (route) => fulfillProto(route, errorBytes('authentication required'), 401),
    })

    await page.goto('/list/1')
    await expect(page).toHaveURL(/\/login\?redirect=/)
  })
})
