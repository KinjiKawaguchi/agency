import olderView from '../../../testdata/timelines-older-view.sample.json' with { type: 'json' }
import sample from '../../../testdata/timelines.sample.json' with { type: 'json' }
import { MalformedAnswer } from './malformedAnswer'
import { readTimelines } from './timelineAnswers'

const [builder] = sample.agents

/** The sample with its one agent changed. */
const withAgent = (change: Record<string, unknown>): unknown => ({ ...sample, agents: [{ ...builder, ...change }] })
const withStep = (change: Record<string, unknown>): unknown => withAgent({ steps: [{ ...builder?.steps[0], ...change }] })

describe('the timelines answer', () => {
  it('is read whole as the node gives it', () => {
    expect(readTimelines(sample)).toEqual(sample)
  })

  it('is read when its node went by an older view of the team, whose time no screen shows', () => {
    const { viewAt, ...read } = olderView
    expect(viewAt).toBe('2026-11-24T11:42:30Z')
    expect(readTimelines(olderView)).toEqual(read)
  })

  it.each(['org', 'team', 'generatedAt', 'since', 'agents'])('is refused without its %s', (key) => {
    expect(() => readTimelines({ ...sample, [key]: undefined })).toThrow(MalformedAnswer)
  })

  it('is refused when an agent has no name, since nothing can be said of whom', () => {
    expect(() => readTimelines(withAgent({ name: '' }))).toThrow(MalformedAnswer)
  })

  it.each([
    ['a state this client does not know', { state: 'sleeping' }],
    ['no id', { id: undefined }],
    ['a change time that is no time', { changedAt: 'soon' }],
    ['no flag for what was withheld', { isWithheld: undefined }],
    ['a line that is not text', { line: 7 }],
    ['a span with no start', { spans: [{ state: 'doing' }] }],
    ['no list of the steps it is made of', { steps: undefined }],
  ])('gives an agent with a step of %s as unreadable, with none of its plan', (_what, change) => {
    expect(readTimelines(withStep(change)).agents).toEqual([{ name: 'builder', steps: [], runs: [], requests: [], isUnreadable: true }])
  })

  it.each([
    ['a run with no start', { runs: [{ id: 'r1' }] }],
    ['a request with no step', { requests: [{ id: 'r-1' }] }],
    ['no list of steps', { steps: undefined }],
  ])('gives an agent with %s as unreadable', (_what, change) => {
    expect(readTimelines(withAgent(change)).agents[0]?.isUnreadable).toBe(true)
  })

  it.each([
    ['succeeded', { outcome: 'succeeded' }],
    ['failed', { outcome: 'failed' }],
    ['stopped', { outcome: 'stopped' }],
    ['a word this client does not know', {}],
    [7, {}],
    [null, {}],
    [undefined, {}],
  ])('keeps a run that ended with the outcome %j', (outcome, read) => {
    const run = { id: 's1.r1', from: '2026-11-24T11:10:00Z', to: '2026-11-24T11:13:00Z' }
    expect(readTimelines(withAgent({ runs: [{ ...run, outcome }] })).agents[0]?.runs).toEqual([{ ...run, ...read }])
  })

  it('takes no outcome of a run that goes on', () => {
    const run = { id: 's1.r1', from: '2026-11-24T11:10:00Z' }
    expect(readTimelines(withAgent({ runs: [{ ...run, outcome: 'failed' }] })).agents[0]?.runs).toEqual([run])
  })

  it('keeps the other agents when one cannot be read', () => {
    const answer = readTimelines({ ...sample, agents: [{ ...builder, name: 'broken', runs: 'none' }, builder] })
    expect(answer.agents.map((agent) => [agent.name, agent.isUnreadable])).toEqual([['broken', true], ['builder', false]])
  })

  it('gives nothing of an agent the node calls unreadable, whatever came with it', () => {
    expect(readTimelines(withAgent({ isUnreadable: true })).agents[0]?.steps).toEqual([])
  })

  it('stops at a plan nested without end', () => {
    const nested = Array.from({ length: 40 }).reduce<Record<string, unknown>>((inner) => ({ ...builder?.steps[0], steps: [inner] }), { ...builder?.steps[0] })
    expect(readTimelines(withAgent({ steps: [nested] })).agents[0]?.isUnreadable).toBe(true)
  })

  it('makes a line and a ref printable', () => {
    const step = readTimelines(withStep({ line: 'a\u202Eb', ref: 'app\u202E#1' })).agents[0]?.steps[0]
    expect([step?.line, step?.ref]).toEqual(['a?b', 'app?#1'])
  })
})
