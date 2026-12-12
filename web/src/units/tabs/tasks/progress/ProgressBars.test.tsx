import { cleanup, render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '../../../../api/client'
import type { ProjectsProgress } from '../../../../../../bindings/ProjectsProgress'
import { createTestNode } from '../../../../test/testDevice'
import { TabProviders } from '../TabProviders'
import { ProgressBars } from './ProgressBars'
import type { ProgressRow } from './progressModel'

const NONE = [0, 0, 0, 0, 0]
const answer: ProjectsProgress = { org: 'acme', generatedAt: '2026-11-24T12:00:00Z', windowHours: [1, 3, 5, 12, 24], projects: [], unavailable: [] }
const row = (key: string, byWindow: number[] | undefined, sinceSeconds: number | undefined, isStalled: boolean, before = 0, whole = 14): ProgressRow => ({
  key,
  team: 'app',
  ref: key,
  title: `Project ${key}`,
  priority: key === 'app#1' ? 'highest' : undefined,
  isRead: byWindow !== undefined,
  sinceSeconds,
  isStalled,
  waiting: 0,
  bar: { whole, done: before + (byWindow ?? []).reduce((sum, one) => sum + one, 0), byWindow, before },
})
const moving = row('app#1', [1, 0, 2, 0, 3], 1200, false, 3)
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
  it('draw the done tasks from the left as parts of the frame, gray before the day, then each window shaded, the oldest darkest', () => {
    const { view, rowOf } = show()
    const bar = within(rowOf('Project app#1')).getByRole('group', { name: 'Project app#1: 9 of 14 tasks done, 6 of them in the last 24 hours' })
    // 3 before the day, then 3, 2 and 1 tasks of the frame's 14, to the four places the page keeps.
    expect([...bar.children].map((part) => (part as HTMLElement).style.width)).toEqual(['21.4286%', '21.4286%', '14.2857%', '7.14286%'])
    expect([...bar.children].map((part) => part.className)).toEqual(['pp-part pp-before', 'pp-part pp-shade-4', 'pp-part pp-shade-2', 'pp-part pp-shade-0'])
    expect(within(bar).getByRole('img')).toHaveAccessibleName('Before the last 24 hours: 3 tasks done')
    expect(within(bar).getAllByRole('button').map((part) => part.getAttribute('aria-label'))).toEqual(['12–24 hours ago: 3 tasks done', '3–5 hours ago: 2 tasks done', 'In the last hour: 1 task done'])
    const ramp = [...view.container.querySelectorAll('.pp-ramp i')].map((swatch) => swatch.className)
    expect(ramp).toEqual(['pp-before', 'pp-shade-4', 'pp-shade-3', 'pp-shade-2', 'pp-shade-1', 'pp-shade-0'])
  })

  it('say each row’s done tasks as a short caption, and draw the whole frame with nothing in it for a project with none done', () => {
    const { rowOf } = show()
    expect(within(rowOf('Project app#1')).getByText('9 of 14 done')).toBeInTheDocument()
    const none = within(rowOf('Project app#2')).getByRole('group')
    expect(none.children).toHaveLength(1)
    const empty = row('app#3', NONE, 60, false, 0)
    cleanup()
    render(
      <TabProviders client={createApiClient(createTestNode().handle)}>
        <ProgressBars rows={[empty]} answer={answer} cut={[]} selected={undefined} onSelect={() => undefined} />
      </TabProviders>,
    )
    expect(screen.getByRole('group', { name: 'Project app#3: 0 of 14 tasks done, 0 of them in the last 24 hours' }).children).toHaveLength(0)
  })

  it('draw the done tasks as one part in no window’s colour when the node gave no split, and say nothing of the day', () => {
    const unsplit: ProgressRow = { ...moving, bar: { whole: 14, done: 9, byWindow: undefined, before: 9 } }
    cleanup()
    render(
      <TabProviders client={createApiClient(createTestNode().handle)}>
        <ProgressBars rows={[unsplit]} answer={answer} cut={[]} selected={undefined} onSelect={() => undefined} />
      </TabProviders>,
    )
    const bar = screen.getByRole('group', { name: 'Project app#1: 9 of 14 tasks done' })
    expect([...bar.children].map((part) => [part.className, (part as HTMLElement).style.width])).toEqual([['pp-part pp-unsplit', '64.2857%']])
    expect(within(bar).queryByRole('button')).not.toBeInTheDocument()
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

  it('pick a window by its part: the other parts dim, and the rows with nothing done in it fade', async () => {
    const user = userEvent.setup()
    const { rowOf } = show()
    await user.click(screen.getByRole('button', { name: 'In the last hour: 1 task done' }))
    const parts = within(rowOf('Project app#1')).getAllByRole('button', { name: /tasks? done/ })
    expect(parts.map((part) => part.getAttribute('aria-pressed'))).toEqual(['false', 'false', 'true'])
    expect(parts.map((part) => part.classList.contains('pp-dim'))).toEqual([true, true, false])
    expect(rowOf('Project app#1')).not.toHaveClass('pp-faded')
    expect(rowOf('Project app#2')).toHaveClass('pp-faded')
    expect(rowOf('Project site#1')).toHaveClass('pp-faded')
    expect(bars().getByRole('status')).toHaveTextContent('In the last hour: 1 task done in 1 project')
  })
})
