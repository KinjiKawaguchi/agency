import type { OrgChart } from '@/api/clientApi'
import { firstVisible, PAGE, rootOf, rowsOf, shiftOf, stackOf, treeOf } from './unitModel'

type ChartUnit = OrgChart['units'][number]
const unit = (id: string, parent?: string): ChartUnit => ({ id, label: id.toUpperCase(), ...(parent === undefined ? {} : { parent }), holds: { people: 0, agents: 0 } })
type Member = OrgChart['members'][number]
const chartOf = (...units: ChartUnit[]): OrgChart => ({ org: 'acme', label: 'Acme', version: 1, shape: 2, units, members: [] })
const withMembers = (chart: OrgChart, ...members: Member[]): OrgChart => ({ ...chart, members })
const member = (id: string, unit?: string, head = false): Member => ({ id, label: id, kind: 'person', ...(unit === undefined ? {} : { unit }), heads: head && unit !== undefined ? [unit] : [] }) as Member

describe('the units of an org as a tree', () => {
  const tree = treeOf(chartOf(unit('a'), unit('b', 'a'), unit('c', 'a'), unit('d', 'b'), unit('e')))

  it('has the top units, the children in the order of the definition, and the way down to a unit', () => {
    expect(tree.roots).toEqual(['a', 'e'])
    expect(tree.childrenOf('a')).toEqual(['b', 'c'])
    expect(tree.childrenOf('d')).toEqual([])
    expect(tree.pathOf('d').map((one) => one.id)).toEqual(['a', 'b', 'd'])
    expect(tree.pathOf('nowhere')).toEqual([])
  })

  it('takes a unit whose parent the chart does not have for a top unit, and does not loop on a cycle', () => {
    const odd = treeOf(chartOf(unit('x', 'missing'), unit('p', 'q'), unit('q', 'p')))
    expect(odd.roots).toEqual(['x'])
    expect(odd.pathOf('p').map((one) => one.id)).toEqual(['q', 'p'])
    expect(rowsOf(odd, new Set(), {}).map((row) => (row.kind === 'unit' ? row.id : '+'))).toEqual(['x'])
  })
})

describe('the rows of the tree', () => {
  const tree = treeOf(chartOf(unit('a'), unit('b', 'a'), unit('c', 'a'), unit('d', 'b'), unit('e')))
  const ids = (rows: ReturnType<typeof rowsOf>) => rows.map((row) => (row.kind === 'unit' ? `${row.id}@${row.depth}` : row.kind === 'person' ? `~${row.card.member.id}@${row.depth}` : row.kind === 'seat' ? `o${row.seat.id}@${row.depth}` : `+${row.parent}@${row.depth}`))

  it('shows the whole tree, a level to the right of its parent, until a unit is folded', () => {
    expect(ids(rowsOf(tree, new Set(), {}))).toEqual(['a@0', 'b@1', 'd@2', 'c@1', 'e@0'])
    expect(ids(rowsOf(tree, new Set(['b']), {}))).toEqual(['a@0', 'b@1', 'c@1', 'e@0'])
    expect(ids(rowsOf(tree, new Set(['a']), {}))).toEqual(['a@0', 'e@0'])
  })

  it('says of a unit whether it has children and whether it is open', () => {
    const rows = rowsOf(tree, new Set(['b']), {})
    expect(rows[1]).toMatchObject({ id: 'b', hasChildren: true, isOpen: false })
    expect(rows[2]).toMatchObject({ id: 'c', hasChildren: false, isOpen: true })
  })

  it(`shows ${PAGE} children of a unit and a row that says how many are left, and ${PAGE} more for each ask`, () => {
    const many = treeOf(chartOf(unit('top'), ...Array.from({ length: 300 }, (_, index) => unit(`k${index}`, 'top'))))
    const first = rowsOf(many, new Set(), {})
    expect(first).toHaveLength(1 + PAGE + 1)
    expect(first.at(-1)).toEqual({ kind: 'more', parent: 'top', depth: 1, rest: 300 - PAGE })
    const next = rowsOf(many, new Set(), { top: 2 * PAGE })
    expect(next).toHaveLength(1 + 2 * PAGE + 1)
    expect(next.at(-1)).toMatchObject({ kind: 'more', rest: 300 - 2 * PAGE })
    expect(rowsOf(many, new Set(), { top: 300 }).at(-1)).toMatchObject({ kind: 'unit', id: 'k299' })
  })

  it('draws a tree 100 levels deep', () => {
    const deep = treeOf(chartOf(unit('u0'), ...Array.from({ length: 99 }, (_, index) => unit(`u${index + 1}`, `u${index}`))))
    const rows = rowsOf(deep, new Set(), {})
    expect(rows).toHaveLength(100)
    expect(rows.at(-1)).toMatchObject({ id: 'u99', depth: 99 })
    expect(deep.pathOf('u99')).toHaveLength(100)
  })
})

describe('a tree that shows one unit alone', () => {
  const chart = withMembers(chartOf(unit('a'), unit('b', 'a'), unit('c', 'a'), unit('d', 'b'), unit('e')), member('m-a', 'a'), member('m-d', 'd'), member('m-e', 'e'), member('nobody'))
  const tree = treeOf({ ...chart, seats: [{ id: 's-d', label: 'S', unit: 'd' }, { id: 's-c', label: 'T', unit: 'c' }] })
  const ids = (rows: ReturnType<typeof rowsOf>) => rows.map((row) => (row.kind === 'unit' ? `${row.id}@${row.depth}` : row.kind === 'person' ? `~${row.card.member.id}@${row.depth}` : row.kind === 'seat' ? `o${row.seat.id}@${row.depth}` : `+${row.parent}@${row.depth}`))
  const open = (more: { unit?: string; person?: string; seat?: string } = {}) => ({ unit: more.unit, person: more.person, seat: more.seat })

  it('has that unit at the left edge, what is under it, and nothing else: none above, none beside, none in no unit', () => {
    expect(ids(rowsOf(tree, new Set(), {}, undefined, 'b'))).toEqual(['b@0', 'd@1', '~m-d@2', 'os-d@2'])
  })

  it('keeps the unit while what is open is under it', () => {
    for (const beside of [open(), open({ unit: 'b' }), open({ unit: 'd' }), open({ person: 'm-d' }), open({ unit: 'a', person: 'm-d' }), open({ seat: 's-d' })]) expect(rootOf(tree, 'b', beside)).toBe('b')
  })

  it('gives the whole org back when what is open is not under it, or the chart no longer has the unit', () => {
    for (const beside of [open({ unit: 'a' }), open({ unit: 'c' }), open({ person: 'm-a' }), open({ person: 'm-e' }), open({ person: 'nobody' }), open({ seat: 's-c' })]) expect(rootOf(tree, 'b', beside)).toBeUndefined()
    expect(rootOf(tree, 'gone', open())).toBeUndefined()
    expect(rootOf(tree, undefined, open({ unit: 'b' }))).toBeUndefined()
  })
})

describe('the rows of a tree a search has narrowed', () => {
  const seat = (id: string, unit?: string) => ({ id, label: id, ...(unit === undefined ? {} : { unit }) })
  const chart = { ...withMembers(chartOf(unit('a'), unit('b', 'a'), unit('c', 'a'), unit('d', 'b'), unit('e')), member('m1', 'a'), member('m2', 'b'), member('m3', 'd'), member('m0')), seats: [seat('s1', 'b'), seat('s0')] }
  const tree = treeOf(chart)
  const ids = (rows: ReturnType<typeof rowsOf>) => rows.map((row) => (row.kind === 'unit' ? row.id : row.kind === 'person' ? `~${row.card.member.id}` : row.kind === 'seat' ? `o${row.seat.id}` : `+${row.parent}`))
  const narrowed = (shown: { whole?: string[]; on?: string[]; people?: string[]; seats?: string[] }) => ({ whole: new Set(shown.whole), on: new Set(shown.on), people: new Set(shown.people), seats: new Set(shown.seats) })

  it('shows the way to what was found and nothing beside it, open though it was folded', () => {
    expect(ids(rowsOf(tree, new Set(['a', 'b']), {}, narrowed({ on: ['a', 'b', 'd'], people: ['m3'] })))).toEqual(['a', 'b', 'd', '~m3'])
  })

  it('shows all that a unit found by its own name holds', () => {
    expect(ids(rowsOf(tree, new Set(['d']), {}, narrowed({ whole: ['b'], on: ['a', 'b'] })))).toEqual(['a', 'b', '~m2', 'os1', 'd', '~m3'])
  })

  it('shows those placed in no unit only when they were found', () => {
    expect(ids(rowsOf(tree, new Set(), {}, narrowed({ people: ['m0'], seats: ['s0'] })))).toEqual(['~m0', 'os0'])
    expect(ids(rowsOf(tree, new Set(), {}, narrowed({})))).toEqual([])
  })

  it('counts "show more" over the units that are shown', () => {
    const kids = Array.from({ length: PAGE + 5 }, (_, index) => `k${index}`)
    const many = treeOf(chartOf(unit('top'), ...kids.map((id) => unit(id, 'top')), unit('other', 'top')))
    const rows = rowsOf(many, new Set(), {}, narrowed({ whole: kids, on: ['top', ...kids] }))
    expect(rows.at(-1)).toEqual({ kind: 'more', parent: 'top', depth: 1, rest: 5 })
  })
})

describe('where the tree slides and what stays on top', () => {
  it('slides left by one level less than the depth of the row being read, and not at all near the top', () => {
    expect([0, 1, 2, 7].map((depth) => shiftOf(depth, 16))).toEqual([0, 0, 16, 96])
  })

  it('stacks the last three ancestors and counts the ones above them', () => {
    const path = ['a', 'b', 'c', 'd', 'e'].map((id) => unit(id))
    const { hidden, shown, hiddenUpTo } = stackOf(path)
    expect([hidden, shown.map((one) => one.id), hiddenUpTo?.id]).toEqual([2, ['c', 'd', 'e'], 'b'])
    expect(stackOf(path.slice(0, 3))).toMatchObject({ hidden: 0, hiddenUpTo: undefined })
    expect(stackOf([])).toMatchObject({ hidden: 0, shown: [] })
  })

  it('finds the first row that is clear of its own stack', () => {
    const bottoms = [30, 60, 90, 120]
    const first = (edge: number | ((index: number) => number), rows = bottoms) => firstVisible(rows.length, (index) => rows[index] as number, typeof edge === 'number' ? () => edge : edge)
    expect(first(0)).toBe(0)
    expect(first(30)).toBe(1)
    expect(first(89)).toBe(2)
    expect(first(120)).toBeUndefined()
    expect(first(0, [])).toBeUndefined()
    // A row with a tall stack of its own can be hidden under it while the one after it, with a short one, is not.
    expect(first((index) => (index === 1 ? 70 : 2))).toBe(0)
    expect(first((index) => (index === 0 ? 40 : index === 1 ? 70 : 2))).toBe(2)
    const asked: number[] = []
    firstVisible(1000, (index) => (asked.push(index), index * 30 + 30), () => 15000)
    expect(asked.length).toBeLessThan(1000)
  })
})

describe('the people and agents under a unit', () => {
  const chart = withMembers(chartOf(unit('a'), unit('b', 'a')), member('m1', 'a'), member('m2', 'a', true), member('m3', 'b'), member('m0'))
  const tree = treeOf({ ...chart, units: chart.units.map((one) => (one.id === 'a' ? { ...one, head: 'm2' } : one)) })
  const ids = (rows: ReturnType<typeof rowsOf>) => rows.map((row) => (row.kind === 'unit' ? `${row.id}@${row.depth}` : row.kind === 'person' ? `~${row.card.member.id}@${row.depth}` : row.kind === 'seat' ? `o${row.seat.id}@${row.depth}` : `+${row.parent}@${row.depth}`))

  it('puts the head first, then the others, a level inside their unit, and those in no unit at the top', () => {
    expect(ids(rowsOf(tree, new Set(), {}))).toEqual(['~m0@0', 'a@0', '~m2@1', '~m1@1', 'b@1', '~m3@2'])
  })

  it('hides them with a folded unit, and counts a unit with only people as one that opens', () => {
    expect(ids(rowsOf(tree, new Set(['a']), {}))).toEqual(['~m0@0', 'a@0'])
    expect(rowsOf(tree, new Set(), {}).find((row) => row.kind === 'unit' && row.id === 'b')).toMatchObject({ hasChildren: true })
  })
})

describe('the rows of seats', () => {
  const seat = (id: string, unit?: string) => ({ id, label: id, ...(unit === undefined ? {} : { unit }) })
  const chart = { ...withMembers(chartOf(unit('a'), unit('b', 'a'), unit('c')), member('m1', 'a'), member('m0')), seats: [seat('s2', 'a'), seat('s0'), seat('s1', 'a'), seat('s3', 'c')] }
  const tree = treeOf(chart)
  const ids = (rows: ReturnType<typeof rowsOf>) => rows.map((row) => (row.kind === 'unit' ? row.id : row.kind === 'person' ? `~${row.card.member.id}` : row.kind === 'seat' ? `o${row.seat.id}@${row.depth}` : '+'))

  it('puts a unit’s seats after its people and before its units, in the node’s order, and those placed in no unit at the top', () => {
    expect(ids(rowsOf(tree, new Set(), {}))).toEqual(['~m0', 'os0@0', 'a', '~m1', 'os2@1', 'os1@1', 'b', 'c', 'os3@1'])
  })

  it('opens and folds a unit that holds only seats', () => {
    expect(rowsOf(tree, new Set(), {}).find((row) => row.kind === 'unit' && row.id === 'c')).toMatchObject({ hasChildren: true })
    expect(ids(rowsOf(tree, new Set(['c']), {}))).not.toContain('os3@1')
  })

  it('draws none where the node does not say the seats', () => {
    const unsaid = treeOf(chartOf(unit('a')))
    expect(unsaid.seatsOf('a')).toEqual([])
    expect(rowsOf(unsaid, new Set(), {})).toEqual([{ kind: 'unit', id: 'a', depth: 0, hasChildren: false, isOpen: true }])
  })
})
