import { render, screen, within } from '@testing-library/react'
import type { KpiInfo, Reading, Readings } from '../../../api/outcomesApi'
import { I18nProvider } from '../../../i18n'
import { ReadingsSection } from './ReadingsSection'

const activation: KpiInfo = { id: 'activation', label: 'Activation', kind: 'adoption', unit: 'percent', goodWhen: 'higher' }
const ready = (team: string, epic: string, before: number, after: number, more: Partial<Reading> = {}): Reading => ({
  team, epic, kpi: 'activation', state: 'ready', shippedOn: '2026-11-10',
  before: { date: '2026-11-01', value: before }, after: { date: '2026-11-20', value: after }, change: after - before, overlapping: [], ...more,
})
const answer: Readings = {
  org: 'acme',
  generatedAt: '2026-11-24T12:00:00Z',
  readings: [
    ready('web', 'login', 40, 45, { epicTitle: 'Login', overlapping: ['search', 'faq'] }),
    ready('app', 'search', 30, 33, { epicTitle: 'Search' }),
    ready('web', 'banner', 40, 40),
  ],
}

function show(readings: Readings = answer) {
  render(<I18nProvider initial="en"><ReadingsSection readings={readings} kpis={[activation]} teamLabels={new Map([['web', 'Web'], ['app', 'App']])} none="No aims." /></I18nProvider>)
}
const team = (label: string) => within(screen.getByRole('heading', { level: 4, name: `${label} team` }).closest('section') as HTMLElement)
const row = (title: string) => within(screen.getByRole('heading', { level: 5, name: title }).closest('li') as HTMLElement)

it('puts each reading under its own team only, in the order of the answer, each row its own', () => {
  const errors = vi.spyOn(console, 'error').mockImplementation(() => undefined)
  show()
  expect(errors.mock.calls.flat().join(' ')).not.toMatch(/same key/)
  errors.mockRestore()
  expect(team('Web').getAllByRole('heading', { level: 5 }).map((one) => one.textContent)).toEqual(['Login', 'banner'])
  expect(team('App').getAllByRole('heading', { level: 5 }).map((one) => one.textContent)).toEqual(['Search'])
})

it('names a work by its title, and by its reference when the answer has no title', () => {
  show()
  expect(screen.getByRole('heading', { level: 5, name: 'Login' })).toBeInTheDocument()
  expect(screen.queryByRole('heading', { level: 5, name: 'login' })).not.toBeInTheDocument()
  expect(screen.getByRole('heading', { level: 5, name: 'banner' })).toBeInTheDocument()
})

it('says no reason a reading cannot be read when it can', () => {
  show()
  expect(document.querySelector('.unit-goal-refusal')).toBeNull()
})

it('marks a movement better or worse only when it is one, and leaves an unchanged one plain', () => {
  show()
  const rose = row('Login').getByText(/^Rose/)
  expect(rose.className).toBe('unit-goal-move is-better')
  expect(within(rose).getByText('better')).toHaveClass('unit-goal-quality')
  const same = row('banner').getByText(/^Unchanged/)
  expect(same.className).toBe('unit-goal-move')
  expect(same.querySelector('.unit-goal-quality')).toBeNull()
})

it('names the works it cannot be told apart from by title, one after another', () => {
  show()
  expect(row('Login').getByText(/^Cannot be told apart from/)).toHaveTextContent('Cannot be told apart from: Search, faq, which shipped in the same span.')
  expect(row('banner').queryByText(/^Cannot be told apart from/)).not.toBeInTheDocument()
})

it('says a change too small to be written in the KPI’s unit is unchanged, without better or worse', () => {
  show({ ...answer, readings: [ready('web', 'tiny', 40, 40.0001)] })
  const moved = row('tiny').getByText(/^Unchanged/)
  expect(moved.className).toBe('unit-goal-move')
  expect(moved.querySelector('.unit-goal-quality')).toBeNull()
})
