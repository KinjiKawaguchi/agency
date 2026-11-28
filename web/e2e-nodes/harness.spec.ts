import { existsSync, readFileSync, writeFileSync } from 'node:fs'
import { createServer } from 'node:net'
import { join } from 'node:path'
import { expect, test } from '@playwright/test'
import { atTerminal, freePort, TestNode } from './harness'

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
