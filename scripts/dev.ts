/**
 * Host-side dev runner: starts the Rust backend and the Vue frontend side by
 * side, prefixes their log lines and shuts everything down when one of them
 * exits (or when the runner is interrupted).
 *
 * Usage: `bun run dev` (runs `gen` first, see the root package.json).
 */
import { join } from 'node:path'

interface Service {
  name: string
  cwd: string
  cmd: string[]
}

const root = import.meta.dir
const services: Service[] = [
  { name: 'backend', cwd: join(root, '..', 'backend'), cmd: ['cargo', 'run'] },
  { name: 'frontend', cwd: join(root, '..', 'frontend'), cmd: ['bun', 'run', 'dev'] },
]

const children: Bun.Subprocess[] = []

function shutdown(signal: string): void {
  for (const child of children) {
    if (child.exitCode === null && child.signalCode === null) {
      child.kill()
    }
  }
  process.exit(signal === 'SIGINT' ? 130 : 143)
}

process.on('SIGINT', () => shutdown('SIGINT'))
process.on('SIGTERM', () => shutdown('SIGTERM'))

async function pipeLines(stream: ReadableStream<Uint8Array>, name: string): Promise<void> {
  const decoder = new TextDecoder()
  const reader = stream.getReader()
  let pending = ''

  const emitLines = () => {
    let newline = pending.indexOf('\n')
    while (newline !== -1) {
      console.log(`[${name}] ${pending.slice(0, newline)}`)
      pending = pending.slice(newline + 1)
      newline = pending.indexOf('\n')
    }
  }

  for (;;) {
    const { done, value } = await reader.read()
    if (done) break
    pending += decoder.decode(value, { stream: true })
    emitLines()
  }

  pending += decoder.decode()
  if (pending.length > 0) {
    console.log(`[${name}] ${pending}`)
  }
}

async function run(service: Service): Promise<{ name: string; code: number }> {
  const child = Bun.spawn({
    cmd: service.cmd,
    cwd: service.cwd,
    stdout: 'pipe',
    stderr: 'pipe',
    env: process.env,
  })
  children.push(child)

  console.log(`[${service.name}] started: ${service.cmd.join(' ')}`)

  await Promise.all([pipeLines(child.stdout, service.name), pipeLines(child.stderr, service.name)])
  const code = await child.exited

  return { name: service.name, code }
}

const runners = services.map(run)
const first = await Promise.race(runners)

console.log(`[${first.name}] exited with code ${first.code}, stopping the rest`)
for (const child of children) {
  if (child.exitCode === null && child.signalCode === null) {
    child.kill()
  }
}
await Promise.allSettled(runners)
process.exit(first.code)
