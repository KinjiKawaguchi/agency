import { convergenceAt } from '../mock/features/convergence'
import { readConvergence } from './convergenceAnswers'
import { MalformedAnswer } from './malformedAnswer'

const NOW = new Date('2026-12-07T12:00:00Z')
const sample = convergenceAt('acme', NOW)
const bad = (text: string): string => text.replaceAll('X', String.fromCodePoint(0x202e))
const home = { node: { origin: 'https://alice.example', label: 'Alice' }, isHome: true, state: 'read', version: 5, isLate: false, teams: [] }
const answerWith = (nodes: unknown[], newest: unknown = { version: 5 }) => ({ org: 'acme', newest, nodes })

describe('reading the convergence answer', () => {
  it('reads the sample as it is: a node of each state and a team of each state, in the node’s order', () => {
    expect(readConvergence(sample)).toEqual(sample)
  })

  it('leaves out what the node leaves out: the newest’s time, a node’s time, and the version a team applied', () => {
    const read = readConvergence(answerWith([{ ...home, teams: [{ team: 'app', state: 'running' }] }]))
    expect(read.newest).toEqual({ version: 5 })
    expect(read.nodes[0]).not.toHaveProperty('tookAt')
    expect(read.nodes[0]).toMatchObject({ teams: [{ team: 'app', state: 'running' }] })
    expect(read.nodes[0]?.state === 'read' ? read.nodes[0].teams[0] : undefined).not.toHaveProperty('applied')
  })

  it('reads a team named as long as an id may be, and one named with digits and hyphens', () => {
    const teams = [{ team: 'a'.repeat(40), state: 'notStarted' }, { team: '0-app-2', state: 'notConfigured' }]
    expect(readConvergence(answerWith([{ ...home, teams }])).nodes[0]).toMatchObject({ teams })
  })

  it('reads a team state it does not know, a newer node’s, as unknown, and keeps no field of it', () => {
    const read = readConvergence(answerWith([{ ...home, teams: [{ team: 'app', state: 'paused', applied: 3 }] }]))
    expect(read.nodes[0]).toMatchObject({ teams: [{ team: 'app', state: 'unknown' }] })
    expect(read.nodes[0]?.state === 'read' ? read.nodes[0].teams[0] : undefined).not.toHaveProperty('applied')
  })

  it('reads a reason code it does not know as unknown, and makes the node’s sentence one printable line', () => {
    const read = readConvergence(answerWith([home, { node: { origin: 'https://b.example', label: 'B' }, isHome: false, state: 'unreachable', reason: bad('down\nX'), code: 'timedOut' }]))
    expect(read.nodes[1]).toEqual({ node: { origin: 'https://b.example', label: 'B' }, isHome: false, state: 'unreachable', reason: 'down ?', code: 'unknown' })
  })

  it('makes a node’s label, its origin and the release it names printable', () => {
    const read = readConvergence(answerWith([{ ...home, node: { origin: bad('https://aX'), label: bad('AliceX') } }, { node: { origin: 'https://b.example', label: 'B' }, isHome: false, state: 'notOffered', release: bad('0.15X') }]))
    expect(read.nodes[0]?.node).toEqual({ origin: 'https://a?', label: 'Alice?' })
    expect(read.nodes[1]).toMatchObject({ release: '0.15?' })
  })

  it.each([
    ['no org', { newest: { version: 1 }, nodes: [] }],
    ['no newest', { org: 'acme', nodes: [] }],
    ['a newest version that is not a whole number', answerWith([], { version: 1.5 })],
    ['a negative newest version', answerWith([], { version: -1 })],
    ['a newest time that is not text', answerWith([], { version: 1, since: 3 })],
    ['nodes that are not a list', { org: 'acme', newest: { version: 1 }, nodes: {} }],
    ['a node with no origin', answerWith([{ ...home, node: { label: 'A' } }])],
    ['a node with an empty label', answerWith([{ ...home, node: { origin: 'https://a', label: '' } }])],
    ['a node with no home flag', answerWith([{ ...home, isHome: 'yes' }])],
    ['a node state it does not know', answerWith([{ ...home, state: 'gone' }])],
    ['a read node with no late flag', answerWith([{ ...home, isLate: undefined }])],
    ['a read node whose version is text', answerWith([{ ...home, version: '5' }])],
    ['a read node whose teams are not a list', answerWith([{ ...home, teams: 'app' }])],
    ['a team with no id', answerWith([{ ...home, teams: [{ state: 'running' }] }])],
    ['a team whose name is not an id', answerWith([{ ...home, teams: [{ team: 'App', state: 'running' }] }])],
    ['a team whose name starts with a hyphen', answerWith([{ ...home, teams: [{ team: '-app', state: 'notStarted' }] }])],
    ['a team whose name is longer than an id', answerWith([{ ...home, teams: [{ team: 'a'.repeat(41), state: 'notStarted' }] }])],
    ['a team whose name has a space', answerWith([{ ...home, teams: [{ team: 'my app', state: 'running' }] }])],
    ['a team with no state', answerWith([{ ...home, teams: [{ team: 'app' }] }])],
    ['a running team whose applied version is text', answerWith([{ ...home, teams: [{ team: 'app', state: 'running', applied: '4' }] }])],
    ['an unreachable node with no code', answerWith([{ node: home.node, isHome: false, state: 'unreachable', reason: 'down' }])],
    ['an unreachable node with no reason', answerWith([{ node: home.node, isHome: false, state: 'unreachable', code: 'refused' }])],
    ['a node not offered with no release', answerWith([{ node: home.node, isHome: false, state: 'notOffered' }])],
  ])('refuses an answer with %s', (_what, raw) => {
    expect(() => readConvergence(raw)).toThrow(MalformedAnswer)
  })
})
