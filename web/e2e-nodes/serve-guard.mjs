#!/usr/bin/env node
// Runs one `agency serve` for the end-to-end runs and stops it when the test process that started it is gone, however that process ended (a kill that
// runs no teardown, a closed terminal, a timeout): a node that nothing stops keeps its port and holds its binary, and its data directory stays.
//   serve-guard.mjs <test process id> <run's temp root> <agency binary> <arguments of the binary...>
// What the node prints goes to this process's own output, which the harness reads. When the harness stops the node it sends this process the interrupt, and
// this passes it on; when the test process is gone, this stops the node the same way and then removes the temp root, as the harness's own stop would.
import { spawn } from 'node:child_process'
import { rmSync } from 'node:fs'

const [parentArgument, root, binary, ...args] = process.argv.slice(2)
const parent = Number(parentArgument)
if (!Number.isInteger(parent) || parent <= 0 || root === undefined || binary === undefined) {
  process.stderr.write('usage: serve-guard.mjs <test process id> <temp root> <binary> [arguments...]\n')
  process.exit(2)
}

/** How often the test process is looked for, and how long the node has after the interrupt before it is killed. */
const WATCH_EVERY_MS = 1_000
const STOP_WITHIN_MS = 4_000

const isRunning = (pid) => {
  try {
    process.kill(pid, 0)
    return true
  } catch (error) {
    // Not allowed to signal it means it exists.
    return error.code === 'EPERM'
  }
}

const node = spawn(binary, args, { stdio: 'inherit' })
let isOrphaned = false
let killer

const stopNode = () => {
  if (node.exitCode !== null || node.signalCode !== null || killer !== undefined) return
  node.kill('SIGINT')
  killer = setTimeout(() => node.kill('SIGKILL'), STOP_WITHIN_MS)
}

const watcher = setInterval(() => {
  if (isRunning(parent)) return
  isOrphaned = true
  clearInterval(watcher)
  stopNode()
}, WATCH_EVERY_MS)

for (const signal of ['SIGINT', 'SIGTERM', 'SIGHUP']) process.on(signal, stopNode)

node.once('exit', (code, signal) => {
  clearInterval(watcher)
  clearTimeout(killer)
  if (isOrphaned) rmSync(root, { recursive: true, force: true })
  process.exit(code ?? (signal === null ? 1 : 128))
})
