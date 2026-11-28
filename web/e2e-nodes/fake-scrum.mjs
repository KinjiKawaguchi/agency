#!/usr/bin/env node
// A stand-in for the harness's runtime command (agency-runtime/1), for the end-to-end runs against real nodes. The node runs it as
// `<scrum> runtime` once for each call: one JSON request on stdin, one JSON response on stdout. What it holds is files in
// SCRUM_STATE_DIR, so a test arranges it and reads what it was told:
//   requests.json   the requests the view lists (written by the test; none when absent)
//   decisions.jsonl each decision the node passed to `decide`, one JSON object a line
import { appendFileSync, existsSync, readFileSync } from 'node:fs'
import { join } from 'node:path'

const dir = process.env.SCRUM_STATE_DIR ?? '.'
const read = (name, fallback) => (existsSync(join(dir, name)) ? JSON.parse(readFileSync(join(dir, name), 'utf8')) : fallback)

const input = readFileSync(0, 'utf8')
const request = JSON.parse(input)
const say = (result) => console.log(JSON.stringify({ result }))
const fail = (status, message) => {
  console.log(JSON.stringify({ error: { status, message } }))
  process.exit(1)
}

switch (request.op) {
  case 'describe':
    say({ runtimes: ['agency-runtime/1'], ops: ['describe', 'view', 'decide'], label: 'Fake runtime' })
    break
  case 'view':
    say({
      org: request.org,
      team: request.team,
      label: 'App',
      generatedAt: new Date().toISOString().replace(/\.\d+Z$/, 'Z'),
      people: [],
      requests: read('requests.json', []),
      work: [],
      epics: [],
    })
    break
  case 'decide':
    appendFileSync(join(dir, 'decisions.jsonl'), `${JSON.stringify(request.decision)}\n`)
    say({})
    break
  default:
    fail(404, `no such op: ${request.op}`)
}
