#!/usr/bin/env node
// A stand-in for the harness's runtime command (agency-runtime/1), for the end-to-end runs against real nodes. The node runs it as
// `<scrum> runtime` once for each call: one JSON request on stdin, one JSON response on stdout. What it holds is files in
// SCRUM_STATE_DIR, so a test arranges it and reads what it was told:
//   requests.json      the requests the view lists (written by the test; none when absent)
//   people.json        the participants the view lists (written by the test; none when absent). An agent with `talkWith` can be written to.
//   reply.json         `{ "text", "afterSeconds" }`: when present, the runtime takes messages (`message` and `conversation`), and the agent
//                      answers each one with this text, that many seconds after it was handed over
//   decisions.jsonl    each decision the node passed to `decide`, one JSON object a line
//   messages.jsonl     each message the node passed to `message` (`{ id, to, text, by }`), one a line
//   conversation.jsonl the entries of the conversation feed, one a line, each with the time it becomes visible (`at`)
import { appendFileSync, existsSync, readFileSync } from 'node:fs'
import { join } from 'node:path'

const dir = process.env.SCRUM_STATE_DIR ?? '.'
const read = (name, fallback) => (existsSync(join(dir, name)) ? JSON.parse(readFileSync(join(dir, name), 'utf8')) : fallback)
const lines = (name) =>
  existsSync(join(dir, name))
    ? readFileSync(join(dir, name), 'utf8')
        .split('\n')
        .filter((line) => line !== '')
        .map((line) => JSON.parse(line))
    : []
const time = (ms) => new Date(ms).toISOString().replace(/\.\d+Z$/, 'Z')

const input = readFileSync(0, 'utf8')
const request = JSON.parse(input)
const say = (result) => console.log(JSON.stringify({ result }))
const fail = (status, message) => {
  console.log(JSON.stringify({ error: { status, message } }))
  process.exit(1)
}
const reply = read('reply.json', undefined)

switch (request.op) {
  case 'describe':
    say({
      runtimes: ['agency-runtime/1'],
      ops: ['describe', 'view', 'decide', ...(reply === undefined ? [] : ['message', 'conversation'])],
      label: 'Fake runtime',
    })
    break
  case 'view':
    say({
      org: request.org,
      team: request.team,
      label: 'App',
      generatedAt: time(Date.now()),
      people: read('people.json', []),
      requests: read('requests.json', []),
      work: [],
      epics: [],
    })
    break
  case 'decide':
    appendFileSync(join(dir, 'decisions.jsonl'), `${JSON.stringify(request.decision)}\n`)
    say({})
    break
  case 'message': {
    if (reply === undefined) fail(404, 'no such op: message')
    const { id, to, text } = request.signed.body
    appendFileSync(join(dir, 'messages.jsonl'), `${JSON.stringify({ id, to, text, by: request.by })}\n`)
    const count = lines('conversation.jsonl').length
    const now = Date.now()
    const common = { member: request.by, participant: to }
    const delivered = { id: `c-${count + 1}`, at: time(now), kind: 'delivered', ...common, message: id }
    const answer = { id: `c-${count + 2}`, at: time(now + 1000 * (reply.afterSeconds ?? 2)), kind: 'reply', ...common, inReplyTo: [id], text: reply.text }
    appendFileSync(join(dir, 'conversation.jsonl'), `${JSON.stringify(delivered)}\n${JSON.stringify(answer)}\n`)
    say({})
    break
  }
  case 'conversation': {
    if (reply === undefined) fail(404, 'no such op: conversation')
    // The cursor is how many entries were given; an entry whose time has not come yet is not given.
    const after = Number(request.after ?? 0)
    const now = time(Date.now())
    const due = lines('conversation.jsonl').filter((entry) => entry.at <= now)
    const entries = due.slice(after, after + request.limit)
    say({ org: request.org, team: request.team, entries, cursor: String(after + entries.length), truncated: after + entries.length < due.length })
    break
  }
  default:
    fail(404, `no such op: ${request.op}`)
}
