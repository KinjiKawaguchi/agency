import { spawn } from 'node:child_process'
import { existsSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs'
import { createServer } from 'node:net'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { expect, test } from '@playwright/test'
import { atTerminal, freePort, TestNode } from './harness'

const GUARD = join(import.meta.dirname, 'serve-guard.mjs')

// The harness itself: a run that fails to start a node, or whose command at the terminal never finishes, fails its test and leaves nothing
// behind, so it never holds the rest of the run.

test('a node that does not answer is stopped and its directories removed before serve throws', async () => {
  const node = TestNode.create({ account: 'alice', label: 'Alice' }, await freePort())
  node.createOrg('acme', 'Acme', 'app', 'App')
  // The node listens on another port than its address, so its Client API is never reached there.
  const elsewhere = await freePort()
  const path = join(node.dir, 'config.json')
  const config = JSON.parse(readFileSync(path, 'utf8')) as Record<string, unknown>
  writeFileSync(path, JSON.stringify({ ...config, listen: `127.0.0.1:${elsewhere}` }))

  await expect(node.serve(2_000)).rejects.toThrow(/did not answer in 2000 ms/)
  expect(existsSync(node.dir)).toBe(false)
  const isAnswering = await fetch(`http://127.0.0.1:${elsewhere}/api/me`).then(
    () => true,
    () => false,
  )
  expect(isAnswering, 'the started agency serve was stopped').toBe(false)
})

test('a node that stops at start is cleaned up before serve throws', async () => {
  // Its port is taken, so `agency serve` cannot listen and stops.
  const taken = createServer()
  const port = await new Promise<number>((done) => taken.listen(0, '127.0.0.1', () => done((taken.address() as { port: number }).port)))
  try {
    const node = TestNode.create({ account: 'alice', label: 'Alice' }, port)
    node.createOrg('acme', 'Acme', 'app', 'App')
    await expect(node.serve(20_000)).rejects.toThrow(/stopped at start/)
    expect(existsSync(node.dir)).toBe(false)
  } finally {
    taken.close()
  }
})

test('a command at the terminal that never finishes fails within its time, and is killed', async () => {
  const started = Date.now()
  await expect(atTerminal('sleep 60', process.env, 1_000)).rejects.toThrow(/did not finish in 1000 ms/)
  expect(Date.now() - started).toBeLessThan(10_000)
})

// A stand-in for the node asking for a root key's passphrase as `agency org-create --passphrase` and `agency root-sign` do: twice for a new key,
// then once to open it. Its terminal echoes what is typed (as the node's may, before it turns echo off), and it says what it read.
const PASSPHRASE = 'a passphrase of the harness test'
const ASKS = `printf 'New passphrase for the root key of acme: '; read first; printf 'Again: '; read again; printf 'Passphrase for the root key of acme: '; read opened`
const SAYS = `[ "$first" = "$again" ] && [ "$again" = "$opened" ] && echo "read the same three times: $opened"`

test('a passphrase is typed at each prompt for it, and is in nothing the call returns or throws', async () => {
  const text = await atTerminal(`${ASKS}; ${SAYS}`, process.env, 10_000, PASSPHRASE)
  expect(text.includes('read the same three times: (the passphrase)'), 'each prompt was answered with the passphrase').toBe(true)
  expect(text.includes(PASSPHRASE), 'the passphrase is not in the text').toBe(false)

  const failure = await atTerminal(`${ASKS}; ${SAYS}; exit 3`, process.env, 10_000, PASSPHRASE).then(
    () => undefined,
    (error: unknown) => String(error),
  )
  expect(failure?.includes('failed (3)'), 'a command that fails throws').toBe(true)
  expect(failure?.includes(PASSPHRASE), 'the passphrase is not in what it throws').toBe(false)
})

test('without a passphrase, a prompt for one is not answered', async () => {
  await expect(atTerminal(ASKS, process.env, 1_000)).rejects.toThrow(/did not finish in 1000 ms/)
})

// The guard `serve` starts the node through: a test process that is killed without running its teardown leaves no node behind.

const isRunning = (pid: number): boolean => {
  try {
    process.kill(pid, 0)
    return true
  } catch {
    return false
  }
}

/** A guard over a stand-in node (a process that writes its id into the temp root and waits), watching a stand-in for the test process. */
async function guarded() {
  const root = mkdtempSync(join(tmpdir(), 'agency-e2e-guard-'))
  const forever = 'setInterval(() => {}, 1000)'
  const testProcess = spawn(process.execPath, ['-e', forever], { stdio: 'ignore' })
  const guard = spawn(process.execPath, [GUARD, String(testProcess.pid), root, process.execPath, '-e', `require('node:fs').writeFileSync(process.argv[1] + '/pid', String(process.pid)); ${forever}`, root], {
    stdio: 'ignore',
    detached: true,
  })
  await expect.poll(() => existsSync(join(root, 'pid')), { timeout: 10_000 }).toBe(true)
  const nodePid = Number(readFileSync(join(root, 'pid'), 'utf8'))
  return { root, testProcess, guard, nodePid }
}

test('a node whose test process is killed is stopped by its guard, and its temp root removed', async () => {
  const { root, testProcess, guard, nodePid } = await guarded()
  try {
    expect(isRunning(nodePid)).toBe(true)
    testProcess.kill('SIGKILL')
    await expect.poll(() => isRunning(nodePid), { timeout: 15_000 }).toBe(false)
    await expect.poll(() => existsSync(root), { timeout: 5_000 }).toBe(false)
  } finally {
    if (guard.pid !== undefined && isRunning(guard.pid)) process.kill(-guard.pid, 'SIGKILL')
    testProcess.kill('SIGKILL')
  }
})

test('a node is left running while its test process runs, and the interrupt stops it and leaves the temp root to the harness', async () => {
  const { root, testProcess, guard, nodePid } = await guarded()
  try {
    await new Promise((wait) => setTimeout(wait, 2_500))
    expect(isRunning(nodePid), 'the guard does not stop a node whose test process runs').toBe(true)
    process.kill(guard.pid as number, 'SIGINT')
    await expect.poll(() => isRunning(nodePid), { timeout: 10_000 }).toBe(false)
    expect(existsSync(root), 'the harness removes the root itself when it stops the node').toBe(true)
  } finally {
    if (guard.pid !== undefined && isRunning(guard.pid)) process.kill(-guard.pid, 'SIGKILL')
    testProcess.kill('SIGKILL')
  }
})
