// @vitest-environment jsdom
import { describe, expect, it } from 'vitest'
import { STATUSES, attempt } from '../test/wireFuzz/harness'
import { edgeInputs } from '../test/wireFuzz/edges'
import { keysOfAll, makeInput, type Body } from '../test/wireFuzz/mutations'
import { FuzzRandom, fuzzConfig } from '../test/wireFuzz/random'
import { SURFACES, type Surface } from '../test/wireFuzz/surfaces'
import { write, type Node } from '../test/wireFuzz/tree'

// Any bytes from the node are read into a value or refused with an error the client names, never an exception out of the reader (agency#2308, item 3).
//
// Every GET call of the client (`SURFACES`: the real call, over a transport that answers as the mock node does except where the bytes under test are) is fed what a node could
// send and what it should not: the fixtures it shares with the iPhone and Android apps with fields dropped, values of the wrong type, huge numbers, text that is not JSON, deep
// nesting, long strings, lone surrogates and bytes that are not text, values of other answers put in, and JSON made at random from the key names of the fixtures; and every value
// of every fixture at its edges. The errors a call may end with are `ApiError` (an answer that is not what the route promises is a 503), `SignInExpiredError` and `UnsafeSegment`; anything else, a `MalformedAnswer` that was not made a 503 among it (a `TypeError` of a
// reader that took a field for what it is not, a `RangeError`) is a defect. The inputs come from a seeded generator (`test/wireFuzz/random.ts`): a failure is made again with
// `AGENCY_FUZZ_SEED`, `AGENCY_FUZZ_SURFACE` and `AGENCY_FUZZ_CASE`.

const config = fuzzConfig()
const chosen = SURFACES.filter((surface) => config.surface === undefined || config.surface === surface.name)
const keys = keysOfAll(SURFACES.flatMap((surface) => surface.fixtures))
const allFixtures = SURFACES.flatMap((surface) => surface.fixtures)

interface Violation {
  key: string
  text: string
}

function describeViolation(surface: Surface, label: string, status: number, body: Body, failure: Error): Violation {
  const preview = (typeof body === 'string' ? body : `<${body.length} bytes>`).slice(0, 300).replaceAll('\n', '\\n')
  const frame = failure.stack?.split('\n').find((line) => line.includes('/src/') && !line.includes('/test/wireFuzz/')) ?? '?'
  return { key: `${failure.name}: ${failure.message.slice(0, 100)} at ${frame.trim()}`, text: `${surface.name} ${label} (seed ${config.seed.toString(16)}, status ${status}): ${failure.name}: ${failure.message.slice(0, 200)}\n      input: ${preview}` }
}

const report = (violations: readonly Violation[]): string =>
  [...new Set(violations.map((one) => one.key))].map((key) => `${key} (${violations.filter((one) => one.key === key).length} cases)\n    ${violations.find((one) => one.key === key)?.text ?? ''}`).join('\n\n')

/** The values at the edges of the fixtures of a call: all of them, or `AGENCY_FUZZ_EDGES` of them picked by the seed. */
function pickedEdges(surface: Surface): Node[] {
  const all = surface.fixtures.flatMap((fixture) => edgeInputs(fixture))
  if (all.length <= config.edges) return all
  return Array.from({ length: config.edges }, (_unused, index) => all[FuzzRandom.forCase(config.seed, `edges ${surface.name}`, index).int(all.length)] as Node)
}

describe('every fixture of every call is an answer the client takes', () => {
  it.each(SURFACES.map((surface) => [surface.name, surface] as const))('%s', async (_name, surface) => {
    for (const [index, fixture] of surface.fixtures.entries()) {
      const outcome = await attempt(surface, write(fixture), 200)
      expect(outcome.violation, `fixture ${index}`).toBeUndefined()
      expect(outcome.value, `fixture ${index} is taken, so that the cases made from it check something`).toBe(true)
    }
  })
})

describe('mutated and random answers give a value or an error the client names', () => {
  it.each(chosen.map((surface) => [surface.name, surface] as const))('%s', { timeout: 20_000 + config.cases * 50 }, async (_name, surface) => {
    const violations: Violation[] = []
    for (const index of config.onlyCase === undefined ? Array.from({ length: config.cases }, (_unused, count) => count) : [config.onlyCase]) {
      const random = FuzzRandom.forCase(config.seed, surface.name, index)
      const body = makeInput(allFixtures.length === 0 ? surface.fixtures : [...surface.fixtures, ...surface.fixtures, random.pick(allFixtures)], keys, random)
      const status = random.chance(85) ? 200 : random.pick(STATUSES)
      const outcome = await attempt(surface, body, status)
      if (outcome.violation !== undefined) violations.push(describeViolation(surface, `case ${index}`, status, body, outcome.violation))
    }
    expect(violations.length === 0 ? '' : `An error that no caller expects:\n\n${report(violations)}`).toBe('')
  })
})

describe('every value of every fixture at its edges gives a value or an error the client names', () => {
  it.each(chosen.map((surface) => [surface.name, surface] as const))('%s', async (_name, surface) => {
    if (config.onlyCase !== undefined) return
    const violations: Violation[] = []
    let index = 0
    let values = 0
    let refusals = 0
    for (const input of pickedEdges(surface)) {
      const body = write(input)
      const outcome = await attempt(surface, body, 200)
      if (outcome.violation !== undefined) violations.push(describeViolation(surface, `edge ${index}`, 200, body, outcome.violation))
      if (outcome.value) values += 1
      else refusals += 1
      index += 1
    }
    expect(violations.length === 0 ? '' : `An error that no caller expects:\n\n${report(violations)}`).toBe('')
    // A call that took every one of these, or refused every one, is not read: the values at the edges are some that it takes and some that it does not.
    expect(values, `${surface.name}: no value at an edge was taken`).toBeGreaterThan(0)
    expect(refusals, `${surface.name}: no value at an edge was refused`).toBeGreaterThan(0)
  })
})
