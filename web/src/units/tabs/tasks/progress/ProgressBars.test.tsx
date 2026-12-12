import { cleanup, render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '../../../../api/client'
import type { ProjectsProgress } from '../../../../../../bindings/ProjectsProgress'
import { createTestNode } from '../../../../test/testDevice'
import { TabProviders } from '../TabProviders'
import { ProgressBars } from './ProgressBars'
import type { ProgressRow } from './progressModel'

const answer: ProjectsProgress = { org: 'acme', generatedAt: '2026-11-24T12:00:00Z', windowHours: [1, 3, 5, 12, 24], projects: [], unavailable: [] }
const row = (key: string, counts: number[] | undefined, sinceSeconds: number | undefined, isStalled: boolean): ProgressRow => ({
  key,
  team: 'app',
  ref: key,
  title: `Project ${key}`,
  priority: key === 'app#1' ? 'highest' : undefined,
  counts,
  total: (counts ?? []).reduce((sum, one) => sum + one, 0),
  sinceSeconds,
  isStalled,
  waiting: 0,
  tasks: { done: 0, total: 0 },
  doneIn24Hours: undefined,
})
const moving = row('app#1', [2, 0, 1, 0, 3], 1200, false)
const stalled = row('app#2', [0, 0, 0, 0, 4], 13 * 3600, true)
const unread = row('site#1', undefined, undefined, false)

function show(cut: readonly string[] = []) {
  const node = createTestNode()
  const view = render(
    <TabProviders client={createApiClient(node.handle)}>
      <ProgressBars rows={[moving, stalled, unread]} answer={answer} cut={cut} selected="app#1" onSelect={() => undefined} />
    </TabProviders>,
  )
  const rowOf = (title: string) => screen.getByText(title).closest('li') as HTMLElement
  return { view, rowOf }
}

const bars = () => within(screen.getByRole('region', { name: 'Progress of each project in the last 24 hours' }))

afterEach(cleanup)

describe('the progress bars', () => {
  it('draw each part as long as its share of the longest bar, shaded by its window, the oldest darkest', () => {
    const { view, rowOf } = show()
    const parts = within(rowOf('Project app#1')).getAllByRole('button', { name: /progress item/ })
    // 3, 1 and 2 items of the longest bar's 6, to the four places the page keeps.
    expect(parts.map((part) => part.style.width)).toEqual(['50%', '16.6667%', '33.3333%'])
    expect(parts.map((part) => part.className)).toEqual(['pp-part pp-shade-4', 'pp-part pp-shade-2', 'pp-part pp-shade-0'])
    const ramp = [...view.container.querySelectorAll('.pp-ramp i')].map((swatch) => swatch.className)
    expect(ramp).toEqual(['pp-shade-4', 'pp-shade-3', 'pp-shade-2', 'pp-shade-1', 'pp-shade-0'])
  })

  it('mark the open project, say a late last move in amber only, and say nothing picked nor cut until there is', () => {
    const { rowOf } = show()
    expect(rowOf('Project app#1')).toHaveAttribute('aria-current', 'true')
    expect(rowOf('Project app#2')).not.toHaveAttribute('aria-current')
    expect(rowOf('Project app#1')).toHaveClass('pp-row')
    expect(within(rowOf('Project app#1')).getByText('20m ago')).toHaveClass('pp-since')
    expect(within(rowOf('Project app#1')).getByText('20m ago')).not.toHaveClass('pp-late')
    expect(within(rowOf('Project app#2')).getByText('13h ago')).toHaveClass('pp-since', 'pp-late')
    expect(screen.queryByRole('button', { name: 'Clear selection' })).not.toBeInTheDocument()
    expect(screen.queryByText(/the oldest hours show less than happened/)).not.toBeInTheDocument()
    expect(screen.getByText('3 projects')).toBeInTheDocument()
  })

  it('show the priority the node gave each project in its row, before its name, and a project with none as none', () => {
    const { rowOf } = show()
    const icon = (title: string) => within(rowOf(title)).getByRole('img', { name: /^Priority / })
    expect(icon('Project app#1')).toHaveAccessibleName('Priority Highest')
    expect(icon('Project app#2')).toHaveAccessibleName('Priority None')
    expect(within(rowOf('Project app#1')).getByTitle('Priority Highest')).toBeInTheDocument()
    const name = rowOf('Project app#1').querySelector('.pp-name') as HTMLElement
    expect([...name.children].map((child) => child.tagName.toLowerCase())).toEqual(['span', 'svg', 'strong', 'span'])
  })

  it('draw the tasks of a project as one bar: gray the ones done before the day, colour the ones done in it, the outline all of them', () => {
    const withTasks = (one: ProgressRow, doneIn24Hours: number | undefined): ProgressRow => ({ ...one, tasks: { done: 9, total: 14 }, doneIn24Hours })
    render(
      <TabProviders client={createApiClient(createTestNode().handle)}>
        <ProgressBars rows={[withTasks(moving, 3), withTasks(stalled, 20), withTasks(unread, undefined)]} answer={answer} cut={[]} selected="app#1" onSelect={() => undefined} />
      </TabProviders>,
    )
    const meterOf = (title: string) => within(screen.getByText(title).closest('li') as HTMLElement).queryByRole('meter')
    const normal = meterOf('Project app#1') as HTMLElement
    expect(normal).toHaveAccessibleName('Project app#1: 9 of 14 tasks done, 3 of them in the last 24 hours')
    expect(normal).toHaveTextContent('9 of 14 done (3 in the last 24 hours)')
    const widths = (meter: HTMLElement) => ['.pp-tasks-before', '.pp-tasks-day'].map((part) => (meter.querySelector(part) as HTMLElement).style.width)
    // 6 and 3 of the 14 tasks, to the four places the page keeps.
    expect(widths(normal)).toEqual(['42.8571%', '21.4286%'])
    // More done in the day than done in all: the part in the day is the done tasks, and nothing is drawn before it.
    const clamped = meterOf('Project app#2') as HTMLElement
    expect(clamped).toHaveAccessibleName('Project app#2: 9 of 14 tasks done, 9 of them in the last 24 hours')
    expect(widths(clamped)).toEqual(['0%', '64.2857%'])
    // A team that was not read has no count of the day, so no bar of it.
    expect(meterOf('Project site#1')).toBeNull()
  })

  it('say a cut team above the rows', () => {
    show(['app'])
    expect(screen.getByText(/the oldest hours show less than happened/)).toBeInTheDocument()
  })

  it('pick the stalled projects by the ring: the count is of those, and the others fade', async () => {
    const user = userEvent.setup()
    const { rowOf } = show()
    const ring = screen.getByRole('button', { name: 'No progress for 3 hours' })
    expect(ring).toHaveAttribute('aria-pressed', 'false')
    await user.click(ring)
    expect(ring).toHaveAttribute('aria-pressed', 'true')
    expect(bars().getByRole('status')).toHaveTextContent('1 project with no progress for 3 hours')
    expect(rowOf('Project app#1')).toHaveClass('pp-row', 'pp-faded')
    expect(rowOf('Project app#2')).not.toHaveClass('pp-faded')
  })

  it('pick a window by its part: the other parts dim, and the rows with nothing in it fade', async () => {
    const user = userEvent.setup()
    const { rowOf } = show()
    await user.click(screen.getByRole('button', { name: 'In the last hour: 2 progress items' }))
    const parts = within(rowOf('Project app#1')).getAllByRole('button', { name: /progress item/ })
    expect(parts.map((part) => part.getAttribute('aria-pressed'))).toEqual(['false', 'false', 'true'])
    expect(parts.map((part) => part.classList.contains('pp-dim'))).toEqual([true, true, false])
    expect(rowOf('Project app#1')).not.toHaveClass('pp-faded')
    expect(rowOf('Project app#2')).toHaveClass('pp-faded')
    expect(rowOf('Project site#1')).toHaveClass('pp-faded')
    expect(bars().getByRole('status')).toHaveTextContent('In the last hour: 2 progress items in 1 project')
  })
})
