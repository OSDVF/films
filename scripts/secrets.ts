/**
 * Scan for leaked secrets with secretlint.
 *
 *   bun run secrets       staged files only (used by the pre-commit hook)
 *   bun run secrets:all   every tracked file
 *
 * secretlint is the root devDependency; run `bun install` once after cloning.
 * Findings are masked by default (secretlint 14+), so a failed scan never
 * echoes the secret itself into the terminal or CI logs.
 */

import { existsSync } from 'node:fs'
import { join } from 'node:path'

const root = join(import.meta.dir, '..')
const scanAll = process.argv.includes('--all')

function gitFiles(args: string[]): string[] {
  const result = Bun.spawnSync({
    cmd: ['git', ...args],
    cwd: root,
    stdout: 'pipe',
    stderr: 'inherit',
  })
  if (result.exitCode !== 0) {
    console.error('secrets: could not list files (is this a git repository?)')
    process.exit(2)
  }
  return new TextDecoder()
    .decode(result.stdout)
    .split('\0')
    .filter(Boolean)
}

// NUL-separated so file names with spaces or quotes survive.
// ACMR: added, copied, modified, renamed - deleted files have nothing to scan.
const files = scanAll
  ? gitFiles(['ls-files', '-z'])
  : gitFiles(['diff', '--cached', '--name-only', '--diff-filter=ACMR', '-z'])

if (files.length === 0) {
  console.log('secrets: nothing to scan')
  process.exit(0)
}

// Prefer the pinned local install; fall back to PATH for `bun link`ed setups.
const local = join(root, 'node_modules', '.bin', 'secretlint')
const bin = existsSync(local) ? local : Bun.which('secretlint')
if (!bin) {
  console.error('secrets: secretlint not found; run `bun install` in the repository root')
  process.exit(2)
}

const result = Bun.spawnSync({
  cmd: [
    bin,
    // Staged paths are literal file names, e.g. frontend/src/pages/[record]/.
    '--no-glob',
    // `git add -f .env` bypasses .gitignore: an ignored file that is staged
    // must still be scanned, so do not let secretlint skip it.
    '--no-gitignore',
    ...files,
  ],
  cwd: root,
  stdin: 'inherit',
  stdout: 'inherit',
  stderr: 'inherit',
})

process.exit(result.exitCode ?? 1)
