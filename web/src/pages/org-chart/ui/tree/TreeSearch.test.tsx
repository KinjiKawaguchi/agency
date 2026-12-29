import { fireEvent, render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { vi } from 'vitest'
import type { OrgChart } from '@/api/clientApi'
import { I18nProvider } from '@/i18n'
import { MOST_HITS } from './unitSearch'
import { UnitTree } from './UnitTree'

vi.mock('@/features/talk-to', () => ({ TalkToOrgAgent: () => null }))

type ChartUnit = OrgChart['units'][number]
type ChartMember = OrgChart['members'][number]
const unit = (id: string, parent?: string): ChartUnit => ({ id, label: `Unit ${id}`, ...(parent === undefined ? {} : { parent }), holds: { people: 0, agents: 0 } })
const person = (id: string, label: string, place?: string): ChartMember => ({ id, label, kind: 'person', heads: [], ...(place === undefined ? {} : { unit: place }) }) as unknown as ChartMember
const chart: OrgChart = {
  org: 'acme',
  label: 'Acme',
  version: 1,
  shape: 2,
  units: [{ ...unit('a'), head: 'carol' }, unit('b', 'a'), unit('c', 'b'), ...Array.from({ length: 40 }, (_, index) => unit(`k${index}`, 'c'))],
  members: [person('alice', 'Alice', 'c'), person('bob', 'Bob'), { ...person('carol', 'Carol', 'c'), heads: ['a'] }],
}

function show() {
  window.localStorage.clear()
  const onSelect = vi.fn()
  const onOpenPerson = vi.fn()
  const drawn = (of: OrgChart) => (
    <I18nProvider initial="en">
      <UnitTree org="acme" chart={of} selected={undefined} onSelect={onSelect} onOpenPerson={onOpenPerson} onOpenSeat={() => undefined} agentStates={{ states: new Map(), isLoading: false }} />
    </I18nProvider>
  )
  const { rerender } = render(drawn(chart))
  return { onSelect, onOpenPerson, user: userEvent.setup(), showChart: (of: OrgChart) => rerender(drawn(of)) }
}
const field = () => screen.getByRole('searchbox', { name: 'Search units and participants' })
const results = () => within(screen.getByRole('list', { name: 'Search results' }))
const tree = () => within(screen.getByRole('group', { name: 'Tree of units' }))

describe('the search over the tree', () => {
  it('shows the matches with the units above them in place of the tree, and the tree as it was once the words are gone', async () => {
    const { user } = show()
    await user.click(tree().getByRole('button', { name: 'Fold Unit b' }))
    await user.type(field(), 'alice')
    expect(screen.queryByRole('group', { name: 'Tree of units' })).toBeNull()
    expect(results().getByRole('button')).toHaveTextContent('Unit a › Unit b › Unit c')
    expect(screen.getByRole('status')).toHaveTextContent('1 result')
    await user.clear(field())
    expect(tree().getByRole('button', { name: 'Open Unit b' })).toBeInTheDocument()
    expect(screen.queryByRole('list', { name: 'Search results' })).toBeNull()
    expect(screen.getByRole('status')).toBeEmptyDOMElement()
  })

  it('opens a unit that was folded away and past the first page: its row is in the tree and has the focus', async () => {
    const { user, onSelect } = show()
    await user.click(tree().getByRole('button', { name: 'Fold Unit a' }))
    await user.type(field(), 'k39')
    await user.click(results().getByRole('button', { name: /Unit k39/ }))
    expect(onSelect).toHaveBeenCalledExactlyOnceWith('k39')
    expect(field()).toHaveValue('')
    expect(tree().getByRole('button', { name: 'Unit k39' })).toHaveFocus()
  })

  it.each([
    ['in a unit', 'alice', 'Alice', 'c'],
    ['in no unit', 'bob', 'Bob', undefined],
  ])('opens a member %s, and puts the focus on their row', async (_where, id, name, place) => {
    const { user, onOpenPerson, onSelect } = show()
    await user.type(field(), id)
    await user.click(results().getByRole('button'))
    expect(onOpenPerson).toHaveBeenCalledExactlyOnceWith(id, place)
    expect(onSelect).not.toHaveBeenCalled()
    expect(tree().getByRole('button', { name })).toHaveFocus()
  })

  it('puts the focus on a head of another unit where they sit, not where they are drawn as its head', async () => {
    const { user } = show()
    await user.type(field(), 'carol')
    await user.click(results().getByRole('button'))
    expect(tree().getAllByRole('button', { name: 'Carol' })).toHaveLength(2)
    expect(document.activeElement?.closest('[data-row]')).toHaveAttribute('data-unit', 'c')
  })

  it('opens a unit that holds a member on the unit’s own row, and the same match again after the focus left it', async () => {
    const { user } = show()
    for (let turn = 0; turn < 2; turn += 1) {
      await user.type(field(), 'unit c')
      await user.click(results().getByRole('button', { name: /^Unit c/ }))
      expect(tree().getByRole('button', { name: 'Unit c' })).toHaveFocus()
    }
  })

  it('leaves the focus where it went after a match was opened, when the chart is read again', async () => {
    const { user, showChart } = show()
    await user.type(field(), 'alice')
    await user.click(results().getByRole('button'))
    await user.click(field())
    showChart({ ...chart, version: 2 })
    expect(field()).toHaveFocus()
  })

  it('lists so many and counts the rest', () => {
    show()
    fireEvent.change(field(), { target: { value: 'unit' } })
    expect(results().getAllByRole('button')).toHaveLength(MOST_HITS)
    expect(screen.getByRole('status')).toHaveTextContent(`${chart.units.length} results`)
    expect(screen.getByText(`${chart.units.length - MOST_HITS} more. Add a word to narrow them.`)).toBeInTheDocument()
  })

  it('says what to do when nothing is found', async () => {
    const { user } = show()
    await user.type(field(), 'zzz')
    expect(screen.getByRole('status')).toHaveTextContent('Nothing found. Change the words, or clear them.')
  })
})
