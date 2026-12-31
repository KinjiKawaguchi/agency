import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { chartOf } from '@/mock/features/chart'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { targetsBelow } from './goalModel'

beforeEach(() => vi.useFakeTimers({ toFake: ['Date'], shouldAdvanceTime: true, now: new Date('2026-11-24T12:00:00Z') }))
afterEach(() => vi.useRealTimers())

const open = (unit: string) => renderApp({ path: `/org/acme/${unit}?tab=goal`, node: createTestNode({ chart: 'goals' }), enrolled: true })
const below = () => screen.findByRole('region', { name: 'Targets of the units below' }, { timeout: 5000 })

describe('the targets of the units below', () => {
  it('are drawn for every reader, a card for each unit that has some, with where it is when it is not right below', async () => {
    open('product')
    const part = within(await below())
    const dev = part.getByRole('link', { name: 'Development' })
    expect(within(dev.closest('li') as HTMLElement).getByText('Target 2d, by Mar 31, 2027')).toBeInTheDocument()
    // The link's name is the unit's, then the unit right above it, which is not this one.
    const app = part.getByRole('link', { name: /^App/ })
    expect(within(app).getByText('Development')).toBeInTheDocument()
    expect(within(app.closest('li') as HTMLElement).getByText('Target 41.5%, by Mar 31, 2027')).toBeInTheDocument()
    expect(part.getAllByRole('link')).toHaveLength(2)
  })

  it('lead to the targets of the unit chosen', async () => {
    const { history } = open('product')
    await userEvent.setup().click(within(await below()).getByRole('link', { name: 'Development' }))
    await waitFor(() => expect(history.location.pathname).toBe('/org/acme/dev'))
    expect(history.location.search).toContain('tab=goal')
  })

  it('are not there for a unit with none below', async () => {
    open('app')
    await screen.findByRole('article', { name: 'Activation' }, { timeout: 5000 })
    expect(screen.queryByRole('region', { name: 'Targets of the units below' })).not.toBeInTheDocument()
  })

  it('leave out a target for a KPI the chart does not list, and a unit left with none', () => {
    const chart = chartOf('acme', 'goals')
    if (chart === undefined) throw new Error('the goals chart is part of the mock node')
    expect(targetsBelow(chart, 'product').map((one) => one.unit.id)).toEqual(['dev', 'app'])
    expect(targetsBelow({ ...chart, kpis: (chart.kpis ?? []).filter((kpi) => kpi.id !== 'activation') }, 'product').map((one) => one.unit.id)).toEqual(['dev'])
  })
})
