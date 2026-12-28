import { act, render, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, vi } from 'vitest'
import type { OrgChart } from '@/api/clientApi'
import { I18nProvider } from '@/i18n'
import { PAGE } from '../../model/unitModel'
import { UnitTree } from './UnitTree'
import type { AgentStates } from '../../model/useAgentStates'

// The talk bubble reads the node, which a tree drawn alone has none of; the page test has it.
vi.mock('@/features/talk-to', () => ({ TalkToOrgAgent: () => null }))

type ChartUnit = OrgChart['units'][number]
const unit = (id: string, parent?: string): ChartUnit => ({ id, label: `Unit ${id}`, ...(parent === undefined ? {} : { parent }), holds: { people: 0, agents: 0 } })
const chartOf = (...units: ChartUnit[]): OrgChart => ({ org: 'acme', label: 'Acme', version: 1, shape: 2, units, members: [] })

const noStates: AgentStates = { states: new Map(), isLoading: false }

function show(chart: OrgChart, props: { selected?: string; onSelect?: (id: string) => void; onOpenPerson?: (member: string, unit: string | undefined) => void; onOpenSeat?: (seat: string, unit: string | undefined) => void; agentStates?: AgentStates } = {}) {
  window.localStorage.clear()
  return render(
    <I18nProvider initial="en">
      <UnitTree org="acme" chart={chart} selected={props.selected} onSelect={props.onSelect ?? (() => undefined)} onOpenPerson={props.onOpenPerson ?? (() => undefined)} onOpenSeat={props.onOpenSeat ?? (() => undefined)} agentStates={props.agentStates ?? noStates} />
    </I18nProvider>,
  )
}
const tree = () => screen.getByRole('group', { name: 'Tree of units' })

afterEach(() => vi.restoreAllMocks())

/** No layout in jsdom: each row is 44px tall, in order, and the list is scrolled so that the row at `index` ends `below` pixels under the top. */
async function scrolledTo(index: number, below = 90): Promise<void> {
  vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockImplementation(function (this: HTMLElement) {
    const at = Array.from(document.querySelectorAll('[data-row]')).indexOf(this)
    const bottom = at < 0 ? 0 : (at - index) * 44 + below
    const top = at < 0 ? 0 : bottom - 44
    return { top, bottom, left: 0, right: 0, width: 0, height: 44, x: 0, y: top, toJSON: () => ({}) }
  })
  await act(async () => {
    screen.getByRole('group', { name: 'Tree of units' }).parentElement?.dispatchEvent(new Event('scroll'))
    await new Promise((resolve) => requestAnimationFrame(() => resolve(undefined)))
  })
}

describe('the tree of units', () => {
  const chart = chartOf(unit('a'), unit('b', 'a'), unit('c', 'a'), unit('d', 'b'), unit('e'))

  it('draws every unit, a parent before its children', () => {
    show(chart)
    expect(within(tree()).getAllByRole('button', { name: /^Unit / }).map((button) => button.textContent)).toEqual(['Unit a', 'Unit b', 'Unit d', 'Unit c', 'Unit e'])
  })

  it('folds a unit and opens it again, saying which it can do', async () => {
    const user = userEvent.setup()
    show(chart)
    await user.click(screen.getByRole('button', { name: 'Fold Unit a' }))
    expect(within(tree()).queryByRole('button', { name: 'Unit b' })).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Open Unit a' })).toHaveAttribute('aria-expanded', 'false')
    await user.click(screen.getByRole('button', { name: 'Open Unit a' }))
    expect(within(tree()).getByRole('button', { name: 'Unit b' })).toBeInTheDocument()
  })

  it('opens a unit on a click and marks the one that is open', async () => {
    const user = userEvent.setup()
    const opened: string[] = []
    show(chart, { selected: 'c', onSelect: (id) => opened.push(id) })
    expect(screen.getByRole('button', { name: 'Unit c' })).toHaveAttribute('aria-current', 'true')
    expect(screen.getByRole('button', { name: 'Unit b' })).not.toHaveAttribute('aria-current')
    await user.click(screen.getByRole('button', { name: 'Unit d' }))
    expect(opened).toEqual(['d'])
  })

  it('shows a page of the children of a unit and the rest a page at a time', async () => {
    const user = userEvent.setup()
    show(chartOf(unit('top'), ...Array.from({ length: 300 }, (_, index) => unit(`k${index}`, 'top'))))
    expect(within(tree()).getAllByRole('button', { name: /^Unit k/ })).toHaveLength(PAGE)
    await user.click(screen.getByRole('button', { name: `Show ${PAGE} more (${300 - PAGE} left)` }))
    expect(within(tree()).getAllByRole('button', { name: /^Unit k/ })).toHaveLength(2 * PAGE)
    expect(screen.getByRole('button', { name: `Show ${PAGE} more (${300 - 2 * PAGE} left)` })).toBeInTheDocument()
  })

  it('says its level on a row from the fifth level, where the steps no longer say it', () => {
    const deep = chartOf(unit('u0'), ...Array.from({ length: 6 }, (_, index) => unit(`u${index + 1}`, `u${index}`)))
    show(deep)
    expect(within(screen.getByRole('button', { name: /^Unit u3/ })).queryByText(/^Level /)).toBeNull()
    expect(within(screen.getByRole('button', { name: /^Unit u4/ })).getByText('Level 5')).toBeInTheDocument()
    expect(within(screen.getByRole('button', { name: /^Unit u6/ })).getByText('Level 7')).toBeInTheDocument()
  })

  it('slides the tree left and stacks the ancestors of the row being read, when the list is scrolled into a deep branch', async () => {
    const deep = chartOf(unit('u0'), ...Array.from({ length: 6 }, (_, index) => unit(`u${index + 1}`, `u${index}`)))
    show(deep)
    await scrolledTo(5)
    await waitFor(() => expect(tree().style.getPropertyValue('--shift')).toBe('64px'))
    const above = screen.getByLabelText('Units above')
    // u5 is at level 5: its ancestors are u0 to u4; three stay on top and the two above them are counted.
    expect(within(above).getByRole('button', { name: '… 2 more levels up' })).toBeInTheDocument()
    expect(within(above).getAllByRole('button').map((button) => button.textContent)).toEqual(['… 2 more levels up', 'Unit u2', '└ Unit u3', '└ Unit u4'])
  })

  it('stacks the whole way down to a unit when its "show more" row is the first one, as it does for any child of it', async () => {
    const many = chartOf(unit('top'), unit('mid', 'top'), ...Array.from({ length: 25 }, (_, index) => unit(`k${index}`, 'mid')))
    show(many)
    // top, mid, k0 to k19, then the row that asks for more; the row before it is still under the stack of its own two lines.
    await scrolledTo(22, 84)
    await waitFor(() => expect(within(screen.getByLabelText('Units above')).getAllByRole('button').map((button) => button.textContent)).toEqual(['Unit top', '└ Unit mid']))
  })

  it('offers only the units that are left, when fewer than a page are', async () => {
    show(chartOf(unit('top'), ...Array.from({ length: 25 }, (_, index) => unit(`k${index}`, 'top'))))
    expect(screen.getByRole('button', { name: 'Show 5 more (5 left)' })).toBeInTheDocument()
  })

  it('stacks the unit a person is under, as for any row of it, when the person is the first row', async () => {
    const withPerson: OrgChart = { ...chartOf(unit('top'), unit('mid', 'top')), members: [{ id: 'm1', label: 'Mia', kind: 'person', unit: 'mid', heads: [] }] }
    show(withPerson)
    // top, mid, then Mia: the row before her is under the stack of its own one line.
    await scrolledTo(2, 60)
    await waitFor(() => expect(within(screen.getByLabelText('Units above')).getAllByRole('button').map((button) => button.textContent)).toEqual(['Unit top', '└ Unit mid']))
  })

  describe('the state of an agent', () => {
    const agents = (): OrgChart => ({
      ...chartOf(unit('top')),
      members: ['w', 'i', 'a', 'u', 'n'].map((id) => ({ id, label: `Agent ${id}`, kind: 'agent' as const, unit: 'top', heads: [] })),
    })
    const rowOf = (label: string): HTMLElement => screen.getByText(label).closest('.unit-person') as HTMLElement
    const dotOf = (label: string): HTMLElement | null => rowOf(label).querySelector('.unit-dot')

    it('is a dot for each state the teams gave, in the words of the talk screen, and none for one that is unknown or not told', () => {
      show(agents(), { agentStates: { states: new Map([['w', 'working'], ['i', 'idle'], ['a', 'away'], ['u', 'unknown']]), isLoading: false } })
      expect(within(rowOf('Agent w')).getByRole('img', { name: 'Working' })).toHaveClass('is-working')
      expect(within(rowOf('Agent i')).getByRole('img', { name: 'Idle' })).toHaveClass('is-idle')
      expect(within(rowOf('Agent a')).getByRole('img', { name: 'Not running' })).toHaveClass('is-away')
      // Never drawn as idle when the node did not say.
      expect(dotOf('Agent u')).toBeNull()
      expect(dotOf('Agent n')).toBeNull()
    })

    it('is a placeholder for an agent without a state while the teams are read, and not for one that has it', () => {
      show(agents(), { agentStates: { states: new Map([['w', 'working']]), isLoading: true } })
      expect(dotOf('Agent n')).toHaveClass('is-loading')
      expect(dotOf('Agent w')).toHaveClass('is-working')
    })

    it('is on no person', () => {
      show({ ...chartOf(unit('top')), members: [{ id: 'p', label: 'Pat', kind: 'person', unit: 'top', heads: [] }] }, { agentStates: { states: new Map([['p', 'working']]), isLoading: true } })
      expect(dotOf('Pat')).toBeNull()
    })
  })
})

describe('the badge of the one who answers for a unit', () => {
  const chart: OrgChart = {
    ...chartOf({ ...unit('a'), head: 'p' }, { ...unit('b'), head: 'p' }),
    members: [{ id: 'p', label: 'Pat', kind: 'person', unit: 'a', heads: ['a', 'b'] }, { id: 'q', label: 'Quinn', kind: 'person', unit: 'a', heads: [] }],
  }
  const rowsOf = (member: string): HTMLElement[] => [...tree().querySelectorAll<HTMLElement>(`[data-person="${member}"]`)]

  it('is on the head where they sit, says of the other place that they hold it too, and is on nobody else', () => {
    show(chart)
    const [home, other] = rowsOf('p') as [HTMLElement, HTMLElement]
    expect(within(home).getByText('Head')).toBeInTheDocument()
    expect(within(other).getByText('Also')).toHaveAttribute('title', 'Sits in Unit a, and is the head here too')
    expect(rowsOf('q')).toHaveLength(1)
    expect(rowsOf('q')[0]?.querySelector('.unit-badge')).toBeNull()
  })
})

describe('the seats in the tree', () => {
  const chart: OrgChart = { ...chartOf(unit('a')), seats: [{ id: 'dan', label: 'Dan', unit: 'a' }] }

  it('draws a seat as a dashed circle, its name and that no one has joined, and opens its page from the unit it is under', async () => {
    const onOpenSeat = vi.fn()
    show(chart, { onOpenSeat })
    const row = tree().querySelector('[data-seat="dan"]') as HTMLElement
    expect(row.querySelector('.seat-circle')).not.toBeNull()
    expect(within(row).getByText('Not joined')).toBeInTheDocument()
    await userEvent.setup().click(within(row).getByRole('button', { name: 'Dan, not joined' }))
    expect(onOpenSeat.mock.calls).toEqual([['dan', 'a']])
  })

  it('stacks the unit of a seat that is the row being read, as it does of a person', async () => {
    show({ ...chartOf(unit('a')), seats: Array.from({ length: 8 }, (_, index) => ({ id: `s${index}`, label: `Seat ${index}`, unit: 'a' })) })
    await scrolledTo(4)
    expect(within(screen.getByRole('group', { name: 'Units above' })).getByRole('button', { name: 'Unit a' })).toBeInTheDocument()
  })
})
