import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { refusalOf } from './refusalOf'

// The refusals are the home node's own words (crates/agency-core/src/conversations/refusal.rs, `in_own_words`): a closed list. The file is read here, so that a sentence the
// node adds or changes fails this test until the page has a line for it.
const rust = readFileSync(join(process.cwd(), '..', 'crates', 'agency-core', 'src', 'conversations', 'refusal.rs'), 'utf8')
const sentence = (name: string): string => /pub const NAME: &str =\s*"([^"]+)";/.exec(rust.replace(new RegExp(`pub const ${name}`), 'pub const NAME'))?.[1] ?? ''
const reasons = [...(/RUNTIME_REASONS: \[&str; \d+\] = \[([^\]]+)\]/.exec(rust)?.[1] ?? '').matchAll(/"([a-z]+)"/g)].map((match) => match[1] ?? '')

describe('the refusals of the team’s node, each as what it means', () => {
  it.each([
    ['MISPLACED', 'node'],
    ['NOT_FRESH', 'expired'],
    ['TAKES_NONE', 'takesNone'],
    ['CUSTODY', 'custody'],
    ['OWNER_ONLY', 'ownerOnly'],
    ['NO_AGENT', 'noAgent'],
    ['RUNTIME_REFUSED', 'runtime'],
    ['REFUSED_BY_TEAM_NODE', 'node'],
  ])('is %s, as %s', (name, kind) => {
    const said = sentence(name)
    expect(said).not.toBe('')
    expect(refusalOf(said)).toEqual({ kind })
  })

  it('knows every reason a runtime gives, and reads the three that are a kind of their own as that kind', () => {
    expect(reasons).toEqual(['signature', 'device', 'custody', 'owner', 'definition', 'expired', 'malformed'])
    const runtime = sentence('RUNTIME_REFUSED')
    const meant = Object.fromEntries(reasons.map((reason) => [reason, refusalOf(`${runtime}: ${reason}`)]))
    expect(meant).toEqual({
      signature: { kind: 'runtime', reason: 'signature' },
      device: { kind: 'runtime', reason: 'device' },
      custody: { kind: 'custody' },
      owner: { kind: 'ownerOnly' },
      definition: { kind: 'runtime', reason: 'definition' },
      expired: { kind: 'expired' },
      malformed: { kind: 'runtime', reason: 'malformed' },
    })
  })

  it('is the team node’s own, with no reason given, for a message the node said nothing of', () => {
    expect(refusalOf(undefined)).toEqual({ kind: 'node' })
  })

  it.each([
    '',
    'only the owner writes',
    'this device cannot write to agents',
    "the team's runtime refused the message: ",
    "the team's runtime refused the message: made up",
    "the team's runtime refused the message: constructor",
    "the team's runtime refused the message:signature",
    // Anything of the length of the runtime's sentence, followed by a reason word, is not that sentence.
    `${'x'.repeat("the team's runtime refused the message: ".length)}custody`,
    'constructor',
    'toString',
    '__proto__',
    'this team takes no messages now ',
    'x'.repeat(10_000),
  ])('is the team node’s own for what is none of the node’s words (%#)', (said) => {
    expect(refusalOf(said)).toEqual({ kind: 'node' })
  })
})
