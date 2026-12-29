import type { PersonStatus, WorkItem } from '@/api/teamview'
import { lineageOf, ownIn, pathTo, tasksOnHandOf, type LineageNode, type TeamWork } from './lineage'

const person = (id: string, label: string, kind: PersonStatus['kind'] = 'agent') => ({ id, label, kind }) as PersonStatus
const item = (ref: string, status: WorkItem['status'], more: Partial<WorkItem> = {}): WorkItem => ({ ref, title: `Task ${ref}`, status, ...more })
const view = (team: string, work: readonly WorkItem[]): TeamWork['view'] => ({ team, people: [person('lead', 'Lead'), person('owner', 'Alice', 'human')], work: [...work] })
const all = (...views: readonly TeamWork['view'][]) => lineageOf(views.map((one) => ({ view: one, isOwn: () => true })))
/** The tree by its references: a task with none under it is its reference alone. */
const drawn = (nodes: readonly LineageNode[]): readonly unknown[] => nodes.map(({ ref, under }) => (under.length === 0 ? ref : [ref, drawn(under)]))

const TOP = { ref: 'a#1', title: 'Epic: The top' }
const MIDDLE = { ref: 'a#2', title: 'The middle', status: 'inProgress', assignee: 'owner', effectivePriority: 'high', children: { total: 3, done: 1 } } as const

describe('the tree of tasks', () => {
  it('has each task under all that it is a part of, and what they share once', () => {
    expect(drawn(all(view('app', [item('a#3', 'inProgress', { parents: [MIDDLE, TOP] }), item('a#4', 'next', { parents: [MIDDLE, TOP] }), item('a#5', 'next', { parents: [TOP] }), item('a#6', 'next')])))).toEqual([['a#1', [['a#2', ['a#3', 'a#4']], 'a#5']], 'a#6'])
  })

  it('puts those at work first, then those that wait for release, then the next, and what they are a part of with the first of them', () => {
    const work = [item('a#3', 'next'), item('a#4', 'release'), item('a#5', 'next', { parents: [TOP] }), item('a#6', 'inProgress', { parents: [TOP] }), item('a#7', 'backlog'), item('a#8', 'done')]
    expect(drawn(all(view('app', work)))).toEqual([['a#1', ['a#6', 'a#5']], 'a#4', 'a#3', 'a#7', 'a#8'])
  })

  it('knows a parent only as far as the board tells', () => {
    const [top] = all(view('app', [item('a#3', 'inProgress', { parents: [MIDDLE, TOP] })]))
    expect(top).toMatchObject({ title: 'The top', state: undefined, priority: undefined, isOwn: false, holder: undefined, progress: undefined })
    expect(top?.under[0]).toMatchObject({ state: 'inProgress', priority: 'high', isFromParent: true, isOwn: false, isBlocked: false, holder: { label: 'Alice', kind: 'human' }, progress: { total: 3, done: 1 } })
  })

  it('says of a task who holds it, that it is blocked and whether its priority is its own', () => {
    const [own, parents, stranger] = all(
      view('app', [
        item('a#3', 'inProgress', { assignee: 'lead', priority: 'low', effectivePriority: 'low', blocked: { reason: 'external', since: '2026-12-01' } }),
        item('a#4', 'release', { effectivePriority: 'highest' }),
        item('a#5', 'next', { assignee: 'x\u202ey' }),
      ]),
    )
    expect(own).toMatchObject({ isBlocked: true, isFromParent: false, holder: { label: 'Lead', kind: 'agent' } })
    expect(parents).toMatchObject({ isBlocked: false, isFromParent: true, holder: undefined })
    expect(stranger?.holder).toEqual({ label: 'x?y', kind: undefined })
  })

  it('is one task where one of theirs is a part of another of theirs, known by itself and with the count that the other gives', () => {
    const middle = item('a#2', 'next', { assignee: 'lead', blocked: { reason: 'external', since: '2026-12-01' }, parents: [TOP] })
    const nodes = all(view('app', [item('a#3', 'inProgress', { parents: [MIDDLE, TOP] }), middle]))
    expect(drawn(nodes)).toEqual([['a#1', [['a#2', ['a#3']]]]])
    expect(nodes[0]?.under[0]).toMatchObject({ isOwn: true, state: 'next', isBlocked: true, holder: { label: 'Lead' }, progress: { total: 3, done: 1 } })
    expect(ownIn(nodes)).toBe(2)
  })

  it('has a task that two teams list once, as the first of them gave it', () => {
    const nodes = all(view('app', [item('a#3', 'next')]), view('web', [item('a#3', 'next'), item('b#1', 'next')]))
    expect(nodes.map(({ ref, team }) => [ref, team])).toEqual([['a#3', 'app'], ['b#1', 'web']])
  })

  it('has a task once where two teams disagree on what it is a part of, as the first of them says', () => {
    const nodes = all(view('app', [item('a#3', 'next', { parents: [TOP] })]), view('web', [item('a#3', 'next')]))
    expect(drawn(nodes)).toEqual([['a#1', ['a#3']]])
    expect(ownIn(nodes)).toBe(1)
  })

  it('takes a word of a later node as one it does not know', () => {
    expect(all(view('app', [item('a#3', 'paused' as 'next', { effectivePriority: 'urgent' as 'high' })]))[0]).toMatchObject({ state: 'unknown', priority: 'unknown' })
  })
})

describe('what someone has on hand', () => {
  const work = [item('a#1', 'inProgress', { assignee: 'lead' }), item('a#2', 'release', { assignee: 'lead' }), item('a#3', 'next', { assignee: 'lead' }), item('a#4', 'backlog', { assignee: 'lead' }), item('a#5', 'done', { assignee: 'lead' }), item('a#6', 'next', { assignee: 'chief' }), item('a#7', 'next')]

  it('is what is at work, waits for release or is next, by the name that each team has for them', () => {
    const memberships = [
      { team: { view: view('app', work) }, person: { id: 'lead' } },
      { team: { view: view('web', work.map((one) => ({ ...one, ref: one.ref.replace('a', 'b') }))) }, person: { id: 'chief' } },
    ]
    expect(drawn(tasksOnHandOf(memberships))).toEqual(['a#1', 'a#2', 'a#3', 'b#6'])
    expect(tasksOnHandOf([])).toEqual([])
  })
})

describe('the way down to a task', () => {
  const nodes = all(view('app', [item('a#3', 'inProgress', { parents: [MIDDLE, TOP] }), item('a#6', 'next')]))

  it('names each task from the top, and nothing for one that is not there', () => {
    expect(pathTo(nodes, 'a#3')).toEqual(['a#1', 'a#2', 'a#3'])
    expect(pathTo(nodes, 'a#6')).toEqual(['a#6'])
    expect(pathTo(nodes, 'a#9')).toEqual([])
  })
})
