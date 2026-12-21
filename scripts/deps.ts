/**
 * Dependency maintenance for both ecosystems.
 *
 * Wired into package.json as:
 *   bun run audit      vulnerabilities (cargo audit + bun audit)
 *   bun run outdated   newer versions available (cargo outdated + bun outdated)
 *   bun run update     update lockfiles within the declared ranges
 *
 * Rust tooling that is not bundled with cargo is reported with an install hint
 * instead of a cryptic "no such command" error.
 */

import { join } from 'node:path'

type Task = 'audit' | 'outdated' | 'update'

interface Step {
  label: string
  cwd: string
  cmd: [string, ...string[]]
  /** Shown when the executable is missing. */
  install?: string
}

const root = join(import.meta.dir, '..')
const backend = join(root, 'backend')
const frontend = join(root, 'frontend')

function stepsFor(task: Task): Step[] {
  switch (task) {
    case 'audit':
      return [
        {
          label: 'backend',
          cwd: backend,
          cmd: ['cargo', 'audit'],
          install: 'cargo install --locked cargo-audit',
        },
        { label: 'frontend', cwd: frontend, cmd: ['bun', 'audit'] },
      ]
    case 'outdated':
      return [
        {
          label: 'backend',
          cwd: backend,
          cmd: ['cargo', 'outdated'],
          install: 'cargo install --locked cargo-outdated',
        },
        { label: 'frontend', cwd: frontend, cmd: ['bun', 'outdated'] },
      ]
    case 'update':
      return [
        // Lockfile-only update, within the ranges in Cargo.toml.
        { label: 'backend', cwd: backend, cmd: ['cargo', 'update'] },
        // Within the ranges in frontend/package.json.
        { label: 'frontend', cwd: frontend, cmd: ['bun', 'update'] },
      ]
  }
}

const task = process.argv[2] as Task | undefined
if (!task || !['audit', 'outdated', 'update'].includes(task)) {
  console.error('usage: bun scripts/deps.ts <audit|outdated|update>')
  process.exit(2)
}

/**
 * Git exports its repository layout to hooks (`GIT_DIR`, `GIT_INDEX_FILE`,
 * ...). Tools that shell out to git must not inherit it: `cargo audit` fetches
 * the advisory database with libgit2 and would otherwise try to lock this
 * project's index while a commit is in progress.
 */
function sanitizedEnv(): NodeJS.ProcessEnv {
  const env = { ...process.env }
  for (const key of [
    'GIT_DIR',
    'GIT_WORK_TREE',
    'GIT_INDEX_FILE',
    'GIT_OBJECT_DIRECTORY',
    'GIT_ALTERNATE_OBJECT_DIRECTORIES',
    'GIT_COMMON_DIR',
    'GIT_NAMESPACE',
    'GIT_PREFIX',
  ]) {
    delete env[key]
  }
  return env
}

const env = sanitizedEnv()

let failed = false
for (const step of stepsFor(task)) {
  if (Bun.which(step.cmd[0]) === null) {
    console.error(
      `[${step.label}] \`${step.cmd[0]}\` not found` +
        (step.install ? `; install it with: ${step.install}` : ''),
    )
    failed = true
    continue
  }

  // Cargo subcommands are separate binaries: probe them before running so a
  // missing tool gets a hint instead of cargo's "no such command" error.
  if (step.install && !hasSubcommand(step)) {
    console.error(
      `[${step.label}] \`${step.cmd.slice(0, 2).join(' ')}\` is not installed;` +
        ` install it with: ${step.install}`,
    )
    failed = true
    continue
  }

  console.log(`[${step.label}] ${step.cmd.join(' ')}`)
  const result = Bun.spawnSync({
    cmd: step.cmd,
    cwd: step.cwd,
    env,
    stdin: 'inherit',
    stdout: 'inherit',
    stderr: 'inherit',
  })
  if (result.exitCode !== 0) {
    console.error(`[${step.label}] exited with code ${result.exitCode}`)
    failed = true
  }
}

function hasSubcommand(step: Step): boolean {
  const probe = Bun.spawnSync({
    cmd: [...step.cmd.slice(0, 2), '--version'],
    cwd: step.cwd,
    stdout: 'ignore',
    stderr: 'ignore',
  })
  return probe.exitCode === 0
}

process.exit(failed ? 1 : 0)
