import fc from 'fast-check'
import { teamOf } from '@/test/views'
import { openItems } from '@/entities/request'
import { holdKey, nextMoment, withMoves, type Move } from './moves'
import { sampleTeamView } from './teamview'
import { requestKey, type Team } from './teams'

// The property: whatever the order in which readings of a team begin, are answered by the node and end, and in which writes are pressed, taken and answered,
//  1. where the node says of each write whether it took it, the request stands at every moment where the last press that was not refused put it: no reading brings it back, or away, in between;
//  2. a reading that began once every write was answered is shown as the node gave it, also where the answer of a write was lost though the node had taken it.
// Bounds: one request, up to 40 steps, any number of readings in flight that end in any order (more than the client makes, which gives an older one up), and writes of one request that go to
// the node one after another, as `useHold` sends them. Not covered: another device that moves the same request while a write is under way; the first reading after it puts that right.

const [, request] = sampleTeamView.requests
if (request === undefined) throw new Error('The sample team has a second request.')
const { id } = request
const key = holdKey(requestKey(sampleTeamView, request))

type Group = 'waits' | 'held'
type Ending = 'taken' | 'refused' | 'lost'

type Step =
  | { do: 'press'; to: Group; ends: Ending }
  /** The node has the next write; its answer reaches the page. */
  | { do: 'arrive' }
  | { do: 'answer' }
  | { do: 'begin' }
  /** The node answers a reading that is in flight; the answer reaches the page. */
  | { do: 'read' | 'end'; which: number }

interface Write {
  name: number
  to: Group
  ends: Ending
  stage: 'pressed' | 'arrived' | 'answered'
}

interface Reading {
  began: number
  /** Every write had been answered when it began. */
  isAfterAll: boolean
  said?: Group
  isOver?: true
}

interface World {
  node: Group
  writes: readonly Write[]
  readings: readonly Reading[]
  shown: Reading & { said: Group }
  moves: ReadonlyMap<number, Move>
}

const HELD = { at: '2026-11-24T12:00:00Z' }
const teamIn = (group: Group): Team => {
  const base = teamOf(sampleTeamView)
  const rest = [...base.mine].filter((one) => one !== id)
  return group === 'held' ? { ...base, hasGroups: true, mine: new Set(rest), held: new Map([[id, HELD]]) } : { ...base, hasGroups: true }
}
const shownIn = ({ shown, moves }: World): Group => (openItems([withMoves(teamIn(shown.said), shown.began, [...moves.values()])]).find((item) => item.request.id === id)?.held === undefined ? 'waits' : 'held')

const change = <One>(all: readonly One[], which: One, by: Partial<One>): readonly One[] => all.map((one) => (one === which ? { ...one, ...by } : one))
const moveOf = ({ to }: Pick<Write, 'to'>, takenAt?: number): Move => ({ key, into: to === 'held' ? { held: HELD } : {}, takenAt })

function answered(world: World, write: Write): World {
  const isTold = write.ends === 'taken'
  const moves = isTold ? new Map([...world.moves, [write.name, moveOf(write, nextMoment())]]) : new Map([...world.moves].filter(([name]) => name !== write.name))
  return { ...world, moves, writes: change(world.writes, write, { stage: 'answered' }) }
}

function next(world: World, step: Step): World {
  const first = world.writes.find(({ stage }) => stage !== 'answered')
  if (step.do === 'press') {
    const name = nextMoment()
    return { ...world, writes: [...world.writes, { name, to: step.to, ends: step.ends, stage: 'pressed' }], moves: new Map([...world.moves, [name, moveOf(step)]]) }
  }
  if (step.do === 'arrive') {
    if (first?.stage !== 'pressed') return world
    return { ...world, node: first.ends === 'refused' ? world.node : first.to, writes: change(world.writes, first, { stage: 'arrived' }) }
  }
  if (step.do === 'answer') return first?.stage === 'arrived' ? answered(world, first) : world
  if (step.do === 'begin') return { ...world, readings: [...world.readings, { began: nextMoment(), isAfterAll: first === undefined }] }
  const open = world.readings.filter((one) => one.isOver === undefined && (step.do === 'read' ? one.said === undefined : one.said !== undefined))
  const reading = open[step.which % open.length]
  if (reading === undefined) return world
  if (step.do === 'read') return { ...world, readings: change(world.readings, reading, { said: world.node }) }
  return { ...world, readings: change(world.readings, reading, { isOver: true }), shown: { ...reading, said: reading.said ?? world.node } }
}

const START: Group = 'waits'
const start = (): World => ({ node: START, writes: [], readings: [], shown: { began: nextMoment(), isAfterAll: false, said: START }, moves: new Map() })

const stepsOf = (...ends: readonly Ending[]): fc.Arbitrary<Step[]> =>
  fc.array(
    fc.oneof(
      fc.record({ do: fc.constant('press' as const), to: fc.constantFrom<Group>('waits', 'held'), ends: fc.constantFrom(...ends) }),
      fc.record({ do: fc.constantFrom('arrive' as const, 'answer' as const, 'begin' as const) }),
      fc.record({ do: fc.constantFrom('read' as const, 'end' as const), which: fc.nat(5) }),
    ),
    { maxLength: 40 },
  )

/** The group of the last press that the page has not learned was refused; where the request was, with none. */
const wished = ({ writes }: World): Group => writes.findLast(({ stage, ends }) => stage !== 'answered' || ends === 'taken')?.to ?? START

describe('the readings of a team and the writes of the viewer, in any order', () => {
  it('keeps the request where the last press put it, until that is refused, whichever reading ends in between', () => {
    fc.assert(
      fc.property(stepsOf('taken', 'refused'), (steps) => {
        steps.reduce((world, step) => {
          const after = next(world, step)
          expect(shownIn(after)).toBe(wished(after))
          return after
        }, start())
      }),
      { numRuns: 2000 },
    )
  })

  it('shows a reading that began after every write was answered as the node gave it, a lost answer among them', () => {
    fc.assert(
      fc.property(stepsOf('taken', 'refused', 'lost'), (steps) => {
        steps.reduce((world, step) => {
          const after = next(world, step)
          if (after.shown.isAfterAll && after.writes.every(({ stage }) => stage === 'answered')) {
            const hasWrittenSince = [...after.moves.values()].some(({ takenAt }) => takenAt !== undefined && takenAt > after.shown.began)
            if (!hasWrittenSince) expect(shownIn(after)).toBe(after.shown.said)
          }
          return after
        }, start())
      }),
      { numRuns: 2000 },
    )
  })

  it('ends where the node is once all is answered and read again', () => {
    fc.assert(
      fc.property(stepsOf('taken', 'refused', 'lost'), (steps) => {
        const world = steps.reduce(next, start())
        const settled = world.writes.flatMap((): Step[] => [{ do: 'arrive' }, { do: 'answer' }])
        const quiet = [...settled].reduce(next, { ...world, readings: [] })
        const read = ([{ do: 'begin' }, { do: 'read', which: 0 }, { do: 'end', which: 0 }] as const).reduce(next, quiet)
        expect(shownIn(read)).toBe(read.node)
      }),
      { numRuns: 1000 },
    )
  })
})
