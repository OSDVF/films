/**
 * Insert pseudo-random film records for local development.
 *
 *   bun run seed [count] [seed]
 *
 * `count` defaults to 50 (max 10000); `seed` defaults to a random value and is
 * printed so a run can be reproduced. Ratings span `0..MAX_RATING` (default 5).
 * Writes to `DATABASE_URL` (Bun loads the repository root .env), or to the
 * docker compose database when no host `psql` is available.
 */

const count = Number.parseInt(process.argv[2] ?? '50', 10)
const seed = Number.parseInt(process.argv[3] ?? String(Date.now() % 0xffff_ffff), 10)

if (!Number.isInteger(count) || count < 1 || count > 10_000) {
  console.error('usage: bun run seed [count 1..10000] [seed]')
  process.exit(2)
}
if (!Number.isInteger(seed)) {
  console.error(`invalid seed: ${process.argv[3]}`)
  process.exit(2)
}

/** Small deterministic PRNG (mulberry32) so a seed reproduces a run exactly. */
function mulberry32(initial: number): () => number {
  let state = initial >>> 0
  return () => {
    state = (state + 0x6d2b_79f5) >>> 0
    let value = state
    value = Math.imul(value ^ (value >>> 15), value | 1)
    value ^= value + Math.imul(value ^ (value >>> 7), value | 61)
    return ((value ^ (value >>> 14)) >>> 0) / 4_294_967_296
  }
}

const rng = mulberry32(seed)
const pick = <T>(items: readonly T[]): T => items[Math.floor(rng() * items.length)]!

const TITLES = [
  'Blade Runner',
  'Dune',
  'Arrival',
  'Heat',
  'Alien',
  'Solaris',
  'Stalker',
  'Amélie',
  'Ran',
  'Metropolis',
  'The Thing',
  'Moon',
  'Drive',
  'Her',
  'Brazil',
  'Paprika',
  'Akira',
  'Rashomon',
  'In the Mood for Love',
  'Spirited Away',
  'Mad Max',
  'Vertigo',
  'The Lighthouse',
  'Parasite',
  'Portrait of a Lady on Fire',
]
const EDITIONS = ['', '', '', ' II', ' Returns', " (Director's Cut)", ' (Remastered)']
const NOTES = [
  'Watched in the cinema.',
  'Rewatch.',
  'Beautiful photography.',
  'Slow but worth it.',
  'Recommended by a friend.',
  'Great soundtrack.',
  'Fell asleep halfway.',
  'Better than expected.',
]

const DAY = 86_400_000
const SPREAD_DAYS = 548 // ~18 months, so several month buckets are filled.

/** Highest rating, mirroring the backend's MAX_RATING (default 5). */
const MAX_RATING = (() => {
  const value = Number.parseInt(process.env.MAX_RATING ?? '', 10)
  return Number.isInteger(value) && value > 0 ? value : 5
})()

interface SeedRecord {
  name: string
  date: string
  rating: number
  description: string
}

const records: SeedRecord[] = Array.from({ length: count }, () => ({
  name: `${pick(TITLES)}${pick(EDITIONS)}`,
  date: new Date(Date.now() - Math.floor(rng() * SPREAD_DAYS) * DAY).toISOString(),
  rating: Math.floor(rng() * (MAX_RATING + 1)),
  description: rng() < 0.5 ? '' : pick(NOTES),
}))

function quote(value: string): string {
  return `'${value.replaceAll("'", "''")}'`
}

const values = records
  .map(
    (record) =>
      `(${quote(record.name)}, ${quote(record.date)}, ${record.rating}, ${quote(record.description)})`,
  )
  .join(',\n  ')

const sql = `INSERT INTO records (name, date, rating, description) VALUES
  ${values};
`

const databaseUrl = process.env.DATABASE_URL
const useHostPsql = Bun.which('psql') !== null && databaseUrl !== undefined
const command = useHostPsql
  ? ['psql', databaseUrl, '-v', 'ON_ERROR_STOP=1', '-q']
  : [
      'docker',
      'compose',
      'exec',
      '-T',
      'db',
      'psql',
      '-v',
      'ON_ERROR_STOP=1',
      '-q',
      '-U',
      process.env.POSTGRES_USER ?? 'films',
      '-d',
      process.env.POSTGRES_DB ?? 'films',
    ]

const psql = Bun.spawn(command, {
  stdin: new TextEncoder().encode(sql),
  stdout: 'inherit',
  stderr: 'inherit',
})
const exitCode = await psql.exited

if (exitCode !== 0) {
  console.error(`seeding failed (exit ${exitCode})`)
  process.exit(exitCode)
}

console.log(`Inserted ${count} records (seed ${seed}).`)

export {}
