import { screen, waitFor, within } from '@testing-library/react'
import { createApiClient } from '@/api/client'
import type { Readings, TargetFigure, UnitReadings } from '@/api/outcomesApi'
import { sampleReadings } from '@/api/outcomesSamples'
import { unitReadingsAt } from '@/mock/features/unitReadings'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { warmUnitPages } from '@/test/warmPages'

// Where the targets of a unit and of the units below it stand, by each unit's own numbers, on the 目標 tab.

beforeAll(() => warmUnitPages(['goal']))
beforeEach(() => vi.useFakeTimers({ toFake: ['Date'], shouldAdvanceTime: true, now: new Date('2026-11-24T12:00:00Z') }))
afterEach(() => vi.useRealTimers())

/** The mock's figures of the top unit, with its Activation changed. */
const activationAs = (change: Partial<TargetFigure>): UnitReadings => {
  const answer = unitReadingsAt('acme', 'product') as unknown as UnitReadings
  return { ...answer, units: answer.units.map((one) => (one.unit !== 'product' ? one : { ...one, targets: one.targets.map((target) => (target.kpi === 'activation' ? { ...target, ...change } : target)) })) }
}
const answered = (body: unknown): Response => new Response(JSON.stringify(body), { headers: { 'content-type': 'application/json' } })

/** A client of the node that counts the reads of the unit's figures and of the org's readings. Each is answered with what is given here, when it is. */
const clientOf = (node: ReturnType<typeof createTestNode>, status?: number, readings?: Readings, figures?: UnitReadings) => {
  const reads = { figures: 0, readings: 0 }
  const client = createApiClient(async (request) => {
    const { pathname } = new URL(request.url, 'http://mock.local')
    if (pathname.endsWith('/outcomes/readings')) {
      reads.readings += 1
      return readings === undefined ? node.handle(request) : answered(readings)
    }
    if (!pathname.endsWith('/readings')) return node.handle(request)
    reads.figures += 1
    if (status !== undefined) return new Response(JSON.stringify({ error: 'No answer.' }), { status })
    return figures === undefined ? node.handle(request) : answered(figures)
  })
  return { client, reads }
}

const open = (options: Parameters<typeof createTestNode>[0], status?: number, readings?: Readings, figures?: UnitReadings) => {
  const node = createTestNode({ chart: 'goals', ...options })
  const { client, reads } = clientOf(node, status, readings, figures)
  renderApp({ path: '/org/acme/product?tab=goal', node, client, enrolled: true })
  return reads
}

const card = async (name: string) => screen.findByRole('article', { name }, { timeout: 5000 })
const below = () => screen.findByRole('region', { name: 'Targets of the units below' }, { timeout: 5000 })
const rowOf = (title: string) => screen.findByRole('heading', { level: 5, name: title }, { timeout: 5000 })
const rowNow = (title: string) => screen.queryByRole('heading', { level: 5, name: title })
const section = () => document.querySelector('.unit-goal-readings')

describe('the owner of a node that says where each unit stands', () => {
  const owner = { outcomes: true, unitReadings: true }

  it('reads a target against the unit’s own number, and nothing of the whole org’s on that card', async () => {
    open(owner)
    const activation = await card('Activation')
    expect(await within(activation).findByRole('img', { name: /% of the way to the target/ })).toBeInTheDocument()
    expect(activation.querySelector('.unit-goal-values strong')).toHaveTextContent(/^47\.2%$/)
    // The course is the unit's own too, with its target across it.
    expect(activation.querySelector('.kpi-trend-target')).not.toBeNull()
    expect(within(activation).getByText(/By Jun 30, 2027/)).toBeInTheDocument()
    expect(within(activation).queryByText('Whole org')).not.toBeInTheDocument()
  })

  it('keeps the direction with one recorded value', async () => {
    const one = { date: '2026-11-22', value: 47.2 }
    open(owner, undefined, undefined, activationAs({ first: one, latest: one, points: [one] }))
    const activation = within(await card('Activation'))
    expect(await activation.findByText('Higher is better.')).toBeInTheDocument()
    expect(activation.queryByText(/^Since /)).toBeNull()
  })

  it('keeps the due date but omits the bar when the first reading equals the target', async () => {
    open(owner, undefined, undefined, activationAs({ first: { date: '2026-10-02', value: 50 } }))
    const activation = within(await card('Activation'))
    expect(await activation.findByText('Since Oct 2')).toBeInTheDocument()
    expect(activation.getByText(/By Jun 30, 2027/)).toBeInTheDocument()
    expect(activation.queryByRole('img', { name: /of the way to the target/ })).toBeNull()
  })

  it('keeps the day of the latest number behind the mark beside it', async () => {
    open(owner)
    const activation = await card('Activation')
    const mark = await within(activation).findByRole('button', { name: 'About the numbers of Activation' })
    expect(document.getElementById(mark.getAttribute('aria-controls') ?? '')).toHaveTextContent('Last number entered: Nov 22')
  })

  it('writes the day of the latest number on the card when the period has no number to draw', async () => {
    open(owner, undefined, undefined, activationAs({ latest: { date: '2026-07-01', value: 47.2 }, points: [] }))
    const activation = await card('Activation')
    expect(await within(activation).findByText('Last number entered: Jul 1')).toBeInTheDocument()
    expect(within(activation).queryByRole('button', { name: 'About the numbers of Activation' })).not.toBeInTheDocument()
  })

  it('says on the card that the unit’s plugin cannot give its numbers now', async () => {
    open(owner, undefined, undefined, activationAs({ unread: true }))
    expect(await within(await card('Activation')).findByText('Plugin: Cannot be read')).toBeInTheDocument()
  })

  it('says Unknown where the unit has no number of its own, and draws no gauge', async () => {
    open(owner)
    const revenue = await card('Monthly revenue')
    expect(await within(revenue).findByText('Unknown')).toBeInTheDocument()
    expect(within(revenue).queryByRole('img')).not.toBeInTheDocument()
  })

  it('lists the finished work under one heading: each with both numbers, or with the day they will be known', async () => {
    open(owner)
    const works = within(await within(await card('Activation')).findByRole('region', { name: 'What finished work changed' }))
    const rows = works.getAllByRole('listitem')
    expect(rows).toHaveLength(3)
    expect(rows[0]).toHaveTextContent(/Shorter sign-up.*37\.5%.*40\.8%/)
    expect(rows[2]).toHaveTextContent(/A guide on the first run.*Known on Dec 1/)
  })

  it('has the heading also where the numbers of all the work are still to come', async () => {
    const waiting = unitReadingsAt('acme', 'product') as unknown as UnitReadings
    const work = waiting.units.flatMap((one) => one.targets).flatMap((one) => one.work).filter((one) => one.state === 'tooEarly').slice(0, 1)
    open(owner, undefined, undefined, activationAs({ work }))
    const works = within(await within(await card('Activation')).findByRole('region', { name: 'What finished work changed' }))
    expect(works.getByRole('heading', { name: 'What finished work changed' })).toBeInTheDocument()
    expect(works.getAllByRole('listitem').map((row) => row.textContent)).toEqual([expect.stringContaining('Known on Dec 1')])
  })

  it('keeps behind each pair of numbers the days they were taken, and the work they cannot be told apart from', async () => {
    open(owner)
    const works = await within(await card('Activation')).findByRole('region', { name: 'What finished work changed' })
    const mark = within(works).getByRole('button', { name: 'About the numbers of Shorter sign-up' })
    const behind = document.getElementById(mark.getAttribute('aria-controls') ?? '')
    expect(behind).toHaveTextContent('Before it shipped 37.5% (Oct 4) → after it 40.8% (Oct 19)')
    expect(behind).toHaveTextContent('Cannot be told apart from: Persistent sessions, which shipped in the same span.')
    // A day still to come has no numbers to say more of.
    expect(within(works).queryByRole('button', { name: 'About the numbers of A guide on the first run' })).not.toBeInTheDocument()
  })

  it('counts the targets below that are met, and says where each stands', async () => {
    open(owner)
    const part = await below()
    expect(await within(part).findByText('Met 1')).toBeInTheDocument()
    expect(within(part).getByText('42%')).toBeInTheDocument()
    expect(within(part).queryByText(/Overdue|Unknown/)).not.toBeInTheDocument()
  })

  it('keeps below the cards only what they do not say: work on another KPI, work not finished, and why one cannot be read', async () => {
    open(owner)
    expect(await rowOf('Mobile layout')).toBeInTheDocument()
    expect(await rowOf('app#14')).toBeInTheDocument()
    await waitFor(() => expect(rowNow('app#12')).toBeNull())
    expect(rowNow('Persistent sessions')).toBeNull()
  })

  it('draws no section where the cards say all of the finished work', async () => {
    const all = sampleReadings as Readings
    const reads = open(owner, undefined, { ...all, readings: all.readings.filter((one) => one.epic === 'app#10' || one.epic === 'app#12') })
    await within(await card('Activation')).findByText('Shorter sign-up')
    await waitFor(() => expect(reads.readings).toBeGreaterThan(0))
    await waitFor(() => expect(section()).toBeNull())
  })

  it('keeps the whole section on a unit with no target', async () => {
    open({ ...owner, chart: 'sample' })
    expect(await rowOf('app#12')).toBeInTheDocument()
  })

  it('says that the numbers could not be read, and puts none of the whole org’s in their place', async () => {
    open(owner, 503)
    expect(await screen.findByText('The numbers of the KPIs could not be read.', undefined, { timeout: 5000 })).toBeInTheDocument()
    expect(within(await card('Activation')).queryByText('Whole org')).not.toBeInTheDocument()
    expect(document.querySelector('.unit-goal-counts')).toBeNull()
    // No card says anything of finished work, so the section is whole.
    expect(await rowOf('app#12')).toBeInTheDocument()
  })
})

describe('where nothing says where a unit stands', () => {
  it('a node without unit figures is not asked, and the cards keep to the whole org’s numbers', async () => {
    const reads = open({ outcomes: true })
    const activation = within(await card('Activation'))
    expect(await activation.findByRole('img', { name: '20% of the way to the target' })).toBeInTheDocument()
    expect(activation.queryByText('Whole org')).toBeNull()
    expect(screen.queryByText('Unknown')).not.toBeInTheDocument()
    expect(reads.figures).toBe(0)
    expect(await rowOf('app#12')).toBeInTheDocument()
  })

  it('anyone but the owner is told no number and no count, and nothing is asked', async () => {
    const reads = open({ unitReadings: true })
    await card('Activation')
    const part = await below()
    await new Promise((resolve) => setTimeout(resolve, 400))
    expect(part.querySelector('.unit-goal-counts')).toBeNull()
    expect(screen.queryByText('Unknown')).not.toBeInTheDocument()
    expect(reads.figures).toBe(0)
  })
})
