import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import type { OnDemand } from '@/shared/lib/loading'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { warmUnitPages } from '@/test/warmPages'

// How often files are asked for again by themselves is in askAgain.test.ts: here each load is one try.
vi.mock('@/shared/lib/loading/askAgain', () => ({ askAgain: (load: () => Promise<unknown>) => load() }))

// The files of what the owner opens on a KPI come, or do not, when the test says so.
const held = vi.hoisted(() => ({ source: undefined as unknown, loads: [] as Array<{ arrive: () => void; fail: () => void }> }))
vi.mock('./parts', () => {
  const source = () => held.source as OnDemand<unknown>
  return { kpiNumbers: { now: () => source().now(), load: () => source().load() } }
})
vi.mock('@/shared/lib/loading/servedBuild', () => ({ servedBuild: () => Promise.resolve('same') }))

let numbers: unknown
beforeAll(async () => {
  numbers = await import('./KpiNumbers')
  await Promise.all([warmUnitPages([]), import('./GoalTab')])
})
beforeEach(async () => {
  const { onDemand } = await import('@/shared/lib/loading')
  held.loads = []
  held.source = onDemand(() => new Promise((resolve, reject) => held.loads.push({ arrive: () => resolve(numbers), fail: () => reject(new TypeError('not loaded')) })))
})

const FAILED = 'This part could not be loaded.'

async function open() {
  const node = createTestNode({ chart: 'goals', now: new Date('2026-11-24T12:00:00Z'), outcomes: true })
  renderApp({ path: '/org/acme/app?tab=goal', node, enrolled: true })
  const article = await screen.findByRole('article', { name: 'Activation' }, { timeout: 5000 })
  const kpi = within(article)
  await kpi.findByRole('button', { name: 'Enter a number' })
  return { article, kpi, user: userEvent.setup() }
}
const last = () => held.loads.at(-1) as (typeof held.loads)[number]

describe('what the owner opens on a KPI', () => {
  it('is not asked for with the tab, but once its button is pointed at, and once for both buttons', async () => {
    const { kpi, user } = await open()
    expect(held.loads).toHaveLength(0)
    await user.hover(kpi.getByRole('button', { name: 'Show history for Activation' }))
    await user.hover(kpi.getByRole('button', { name: 'Enter a number' }))
    expect(held.loads).toHaveLength(1)
  })

  it('is asked for when its button is reached with the keyboard', async () => {
    const { kpi } = await open()
    act(() => kpi.getByRole('button', { name: 'Enter a number' }).focus())
    expect(held.loads).toHaveLength(1)
  })

  it('has its place held until the line that enters a number is here', async () => {
    const { article, kpi, user } = await open()
    await user.click(kpi.getByRole('button', { name: 'Enter a number' }))
    expect(article.querySelector('[aria-busy="true"] .unit-goal-enter-shape')).not.toBeNull()
    expect(kpi.queryByRole('form')).not.toBeInTheDocument()
    await act(async () => last().arrive())
    expect(await kpi.findByRole('form', { name: 'Enter a number: Activation' })).toBeInTheDocument()
    expect(article.querySelector('.unit-goal-enter-shape')).toBeNull()
  })

  it('has its place held until the numbers entered are here', async () => {
    const { article, kpi, user } = await open()
    await user.click(kpi.getByRole('button', { name: 'Show history for Activation' }))
    expect(article.querySelector('[aria-busy="true"] .skeleton')).not.toBeNull()
    await act(async () => last().arrive())
    expect(await kpi.findByRole('table', { name: 'History: Activation' })).toBeInTheDocument()
  })

  it.each([
    ['Enter a number', 'form'],
    ['Show history for Activation', 'table'],
  ] as const)('says after a press of "%s" that it did not come, and is asked for again at a press', async (name, role) => {
    const { kpi, user } = await open()
    await user.hover(kpi.getByRole('button', { name }))
    await act(async () => last().fail())
    // Only what was pressed is told: nothing was, so far.
    expect(kpi.queryByRole('alert')).not.toBeInTheDocument()
    await user.click(kpi.getByRole('button', { name }))
    await waitFor(() => expect(held.loads).toHaveLength(2))
    await act(async () => last().fail())
    expect(await kpi.findByRole('alert')).toHaveTextContent(FAILED)
    await user.click(kpi.getByRole('button', { name: 'Load again' }))
    await waitFor(() => expect(held.loads).toHaveLength(3))
    await act(async () => last().arrive())
    expect(await kpi.findByRole(role)).toBeInTheDocument()
    expect(kpi.queryByText(FAILED)).not.toBeInTheDocument()
  })
})
