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
    expect(Object.keys(read.newest)).toEqual(['version'])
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
    ['an answer that is not an object', 'acme', 'answer'],
    ['an answer that is a list', [], 'answer'],
    ['an answer that is null', null, 'answer'],
    ['a node that is a list', answerWith([[]]), 'node'],
    ['no org', { newest: { version: 1 }, nodes: [] }, 'org'],
    ['an empty org', { org: '', newest: { version: 1 }, nodes: [] }, 'org'],
    ['no newest', { org: 'acme', nodes: [] }, 'newest version'],
    ['a newest that is a list', { org: 'acme', newest: [], nodes: [] }, 'newest version'],
    ['a newest version that is not a whole number', answerWith([], { version: 1.5 }), 'newest version'],
    ['a newest version that is text', answerWith([], { version: '1' }), 'newest version'],
    ['a negative newest version', answerWith([], { version: -1 }), 'newest version'],
    ['a newest time that is not text', answerWith([], { version: 1, since: 3 }), 'time of the newest version'],
    ['nodes that are not a list', { org: 'acme', newest: { version: 1 }, nodes: {} }, 'nodes'],
    ['a node that is not an object', answerWith(['alice']), 'node'],
    ['a node with no node record', answerWith([{ ...home, node: undefined }]), 'node'],
    ['a node with no origin', answerWith([{ ...home, node: { label: 'A' } }]), 'origin'],
    ['a node with an empty label', answerWith([{ ...home, node: { origin: 'https://a', label: '' } }]), 'label'],
    ['a node with no home flag', answerWith([{ ...home, isHome: 'yes' }]), 'home flag'],
    ['a node state it does not know', answerWith([{ ...home, state: 'gone' }]), 'node state'],
    ['a node with no state', answerWith([{ ...home, state: undefined }]), 'node state'],
    ['a read node with no late flag', answerWith([{ ...home, isLate: undefined }]), 'late flag'],
    ['a read node whose version is text', answerWith([{ ...home, version: '5' }]), 'version'],
    ['a read node whose version is negative', answerWith([{ ...home, version: -1 }]), 'version'],
    ['a read node whose time is not text', answerWith([{ ...home, tookAt: 4 }]), 'time it took the version'],
    ['a read node behind since what is not text', answerWith([{ ...home, behindSince: 4 }]), 'time it is behind since'],
    ['a read node whose teams are not a list', answerWith([{ ...home, teams: 'app' }]), 'teams'],
    ['a team that is not an object', answerWith([{ ...home, teams: ['app'] }]), 'team'],
    ['a team with no id', answerWith([{ ...home, teams: [{ state: 'running' }] }]), 'team'],
    ['a team whose name is not an id', answerWith([{ ...home, teams: [{ team: 'App', state: 'running' }] }]), 'team'],
    ['a team whose name starts with a hyphen', answerWith([{ ...home, teams: [{ team: '-app', state: 'notStarted' }] }]), 'team'],
    ['a team whose name is longer than an id', answerWith([{ ...home, teams: [{ team: 'a'.repeat(41), state: 'notStarted' }] }]), 'team'],
    ['a team whose name has a space', answerWith([{ ...home, teams: [{ team: 'my app', state: 'running' }] }]), 'team'],
    ['a team with no state', answerWith([{ ...home, teams: [{ team: 'app' }] }]), 'team state'],
    ['a team whose state is not text', answerWith([{ ...home, teams: [{ team: 'app', state: 5 }] }]), 'team state'],
    ['a running team whose applied version is text', answerWith([{ ...home, teams: [{ team: 'app', state: 'running', applied: '4' }] }]), 'applied version'],
    ['an unreachable node with no code', answerWith([{ node: home.node, isHome: false, state: 'unreachable', reason: 'down' }]), 'reason code'],
    ['an unreachable node with no reason', answerWith([{ node: home.node, isHome: false, state: 'unreachable', code: 'refused' }]), 'reason'],
    ['a node not offered with no release', answerWith([{ node: home.node, isHome: false, state: 'notOffered' }]), 'release'],
  ])('refuses an answer with %s, saying which part is bad', (_what, raw, part) => {
    expect(() => readConvergence(raw)).toThrow(MalformedAnswer)
    expect(() => readConvergence(raw)).toThrow(`has a bad ${part}.`)
  })

  it('reads a version of 0, the newest when no node answered, and one a team applied', () => {
    const read = readConvergence(answerWith([{ ...home, version: 0, teams: [{ team: 'app', state: 'running', applied: 0 }] }], { version: 0 }))
    expect(read.newest).toEqual({ version: 0 })
    expect(read.nodes[0]).toMatchObject({ version: 0, teams: [{ team: 'app', state: 'running', applied: 0 }] })
  })

  it('reads the times the node gives, of the newest version and of a node that took it', () => {
    const read = readConvergence(answerWith([{ ...home, tookAt: '2026-12-07T11:00:00Z' }], { version: 5, since: '2026-12-07T10:00:00Z' }))
    expect(read.newest).toEqual({ version: 5, since: '2026-12-07T10:00:00Z' })
    expect(read.nodes[0]).toMatchObject({ tookAt: '2026-12-07T11:00:00Z' })
  })
})
