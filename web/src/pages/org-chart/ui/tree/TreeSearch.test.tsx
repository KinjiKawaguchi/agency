import { fireEvent, render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { vi } from 'vitest'
import type { OrgChart } from '@/api/clientApi'
import { I18nProvider } from '@/i18n'
import { PAGE } from '../../model/unitModel'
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
  units: [unit('a'), unit('b', 'a'), unit('c', 'b'), ...Array.from({ length: 40 }, (_, index) => unit(`k${index}`, 'c'))],
  members: [person('alice', 'Alice', 'c'), person('dan', 'Dan', 'b'), person('bob', 'Bob')],
}

function show() {
  window.localStorage.clear()
  const onSelect = vi.fn()
  const onOpenPerson = vi.fn()
  render(
    <I18nProvider initial="en">
      <UnitTree org="acme" chart={chart} selected={undefined} onSelect={onSelect} onOpenOrg={() => undefined} onOpenPerson={onOpenPerson} onOpenSeat={() => undefined} agentStates={{ states: new Map(), isLoading: false }} />
    </I18nProvider>,
  )
  return { onSelect, onOpenPerson, user: userEvent.setup() }
}
const field = () => screen.getByRole('searchbox', { name: 'Search units and participants' })
const tree = () => within(screen.getByRole('group', { name: 'Tree of units' }))
const unitRows = () => tree().queryAllByRole('button', { name: /^Unit / }).map((row) => row.textContent)

describe('the search over the tree', () => {
  it('leaves in the tree what was found and the units above it, open, and the tree as it was once the words are gone', async () => {
    const { user } = show()
    await user.click(tree().getByRole('button', { name: 'Fold Unit b' }))
    await user.type(field(), 'alice')
    expect(unitRows()).toEqual(['Unit a', 'Unit b', 'Unit c'])
    expect(tree().getByRole('button', { name: 'Alice' })).toBeInTheDocument()
    expect(tree().queryByRole('button', { name: 'Dan' })).toBeNull()
    expect(tree().getByRole('button', { name: 'Fold Unit b' })).toBeDisabled()
    expect(screen.getByRole('status')).toBeEmptyDOMElement()
    await user.clear(field())
    expect(tree().getByRole('button', { name: 'Open Unit b' })).toBeEnabled()
    // Folded as it was: what is under the unit is away again.
    expect(tree().queryByRole('button', { name: 'Dan' })).toBeNull()
  })

  it('shows all that a unit found by its name holds', () => {
    show()
    fireEvent.change(field(), { target: { value: 'unit b' } })
    expect(tree().getByRole('button', { name: 'Dan' })).toBeInTheDocument()
    expect(tree().getByRole('button', { name: 'Alice' })).toBeInTheDocument()
  })

})

describe('opening a search result', () => {
  it('keeps in the tree what was opened from it while narrowed: the units above open, and past the first page', async () => {
    const { user, onSelect } = show()
    await user.click(tree().getByRole('button', { name: 'Fold Unit a' }))
    await user.click(tree().getByRole('button', { name: 'Fold Acme' }))
    await user.type(field(), 'k39')
    await user.click(tree().getByRole('button', { name: 'Unit k39' }))
    expect(onSelect).toHaveBeenCalledExactlyOnceWith('k39')
    await user.clear(field())
    expect(tree().getByRole('button', { name: 'Unit k39' })).toBeInTheDocument()
    expect(unitRows().length).toBeGreaterThan(PAGE + 3)
  })

  it.each([
    ['in a unit', 'alice', 'Alice', 'c'],
    ['in no unit', 'bob', 'Bob', undefined],
  ])('opens a member %s that the words found', async (_where, id, name, place) => {
    const { user, onOpenPerson, onSelect } = show()
    await user.type(field(), id)
    await user.click(tree().getByRole('button', { name }))
    expect(onOpenPerson).toHaveBeenCalledExactlyOnceWith(id, place)
    expect(onSelect).not.toHaveBeenCalled()
    expect(field()).toHaveValue(id)
  })

  it('says that nothing was found', async () => {
    const { user } = show()
    await user.type(field(), 'zzz')
    expect(screen.getByRole('status')).toHaveTextContent('Nothing found')
    expect(unitRows()).toEqual([])
  })
})
