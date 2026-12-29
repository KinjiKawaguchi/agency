import sample from '../../../../../../../testdata/client/tickets.json' with { type: 'json' }
import { render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import type { OrgChart } from '@/api/clientApi'
import { createTestNode } from '@/test/testDevice'
import { readTickets, type OrgTicketsAnswer, type ShownTicket } from '@/api/ticketsAnswers'
import { PAGE } from './taskModel'
import { TabProviders } from './TabProviders'
import { TasksView } from './TasksView'
import { loadTaskParts } from './parts'

beforeAll(() => loadTaskParts())

type ChartUnit = OrgChart['units'][number]
const unit = (id: string, parent?: string, team = false): ChartUnit => ({ id, label: `Unit ${id}`, ...(parent === undefined ? {} : { parent }), ...(team ? { team: { node: 'https://alice.example' } } : {}), holds: { people: 0, agents: 0 } })
const oneTeam: OrgChart = { org: 'acme', label: 'Acme', version: 1, shape: 2, units: [unit('top'), unit('app', 'top', true)], members: [] }
const answer = readTickets(sample)
const app = answer.teams[0] as OrgTicketsAnswer['teams'][number]

function show(given: OrgTicketsAnswer = answer, locale: 'en' | 'ja' = 'en', chart: OrgChart = oneTeam) {
  window.localStorage.clear()
  const node = createTestNode({ moreOrgs: false })
  const client = createApiClient((request) => node.handle(request))
  const view = (answerNow: OrgTicketsAnswer) => (
    <TabProviders client={client} locale={locale}>
      <TasksView chart={chart} unit="top" answer={answerNow} />
    </TabProviders>
  )
  const rendered = render(view(given))
  return { again: (answerNow: OrgTicketsAnswer) => rendered.rerender(view(answerNow)) }
}

const ticket = (ref: string, status: ShownTicket['status'], title = ref): ShownTicket => ({ ref, title, status, pullRequests: [] })
const withTickets = (epics: ReadonlyArray<{ ref: string; children: readonly ShownTicket[] }>, alone: readonly ShownTicket[]): OrgTicketsAnswer => ({
  ...answer,
  teams: [{ ...app, epics: epics.map(({ ref, children }) => ({ ...ticket(ref, 'inProgress'), children })), withoutEpic: alone }],
})
/** The titles of the rows of the tree, from the top down. */
const titles = (): string[] => [...document.querySelectorAll('.ut-node-title')].map((one) => one.textContent ?? '')
const states = () => within(screen.getByRole('group', { name: 'State' }))

describe('the tree of a unit’s tasks', () => {
  it('keeps the parents of a matching task in order, even when they follow it in the answer', async () => {
    const user = userEvent.setup()
    const children = [
      { ...ticket('leaf', 'next'), parent: 'branch' },
      { ...ticket('branch', 'done'), parent: 'trunk' },
      ticket('unrelated', 'done'),
      ticket('trunk', 'backlog'),
    ]
    show(withTickets([{ ref: 'project', children }], []))
    await user.click(states().getByRole('button', { name: 'Next' }))
    expect(titles()).toEqual(['project', 'trunk', 'branch', 'leaf'])
    expect(screen.getByRole('button', { name: /branch/ })).toHaveClass('ut-parent')
    const leaf = screen.getByRole('button', { name: /leaf/ })
    expect(leaf.closest('.ut-under .ut-under .ut-under')).not.toBeNull()
    leaf.focus()
    await user.keyboard('{Enter}')
    expect(screen.getByRole('heading', { name: 'leaf' })).toBeVisible()
  })

  it('shows every task once when a parent is absent or leads back to its child', () => {
    const children = [
      { ...ticket('one', 'next'), parent: 'two' },
      { ...ticket('two', 'next'), parent: 'one' },
      { ...ticket('three', 'next'), parent: 'absent' },
    ]
    show(withTickets([{ ref: 'project', children }], []))
    expect(titles().toSorted()).toEqual(['one', 'project', 'three', 'two'])
  })

  it('is what the tab opens on, with each task under its project', () => {
    show()
    expect(screen.getByRole('button', { name: 'Tree' })).toHaveAttribute('aria-pressed', 'true')
    const project = screen.getByRole('button', { name: /Sign in with a passkey/ })
    expect(project).toHaveClass('ut-parent')
    const under = project.closest('li')?.querySelector('.ut-under') as HTMLElement
    expect(within(under).getByText('Ask for a passkey on the sign-in page')).toBeInTheDocument()
  })

  it('puts what is done behind what is not, under a project and among the top rows, and keeps the node’s order otherwise', () => {
    show(
      withTickets(
        [
          { ref: 'finished', children: [ticket('f1', 'done')] },
          { ref: 'open', children: [ticket('o1', 'done'), ticket('o2', 'backlog'), ticket('o3', 'inProgress')] },
        ],
        [ticket('a1', 'done'), ticket('a2', 'next')],
      ),
    )
    expect(titles()).toEqual(['open', 'o2', 'o3', 'o1', 'a2', 'finished', 'f1', 'a1'])
  })

  it('offers all and the states that have a task, and narrows to one with its projects', async () => {
    const user = userEvent.setup()
    show(withTickets([{ ref: 'one', children: [ticket('o1', 'done')] }, { ref: 'two', children: [ticket('t1', 'next')] }], [ticket('a1', 'backlog')]))
    expect(states().getAllByRole('button').map((one) => one.textContent)).toEqual(['All', 'Backlog', 'Next', 'Done'])
    await user.click(states().getByRole('button', { name: 'Next' }))
    expect(titles()).toEqual(['two', 't1'])
    await user.click(states().getByRole('button', { name: 'Next' }))
    expect(titles()).toEqual(['two', 't1'])
    await user.click(states().getByRole('button', { name: 'All' }))
    expect(titles()).toEqual(['two', 't1', 'a1', 'one', 'o1'])
  })

  it('says that nothing matches, and the way out clears the state too', async () => {
    const user = userEvent.setup()
    const { again } = show(withTickets([], [ticket('a1', 'next'), ticket('a2', 'done')]))
    await user.click(states().getByRole('button', { name: 'Next' }))
    again(withTickets([], [ticket('a2', 'done')]))
    expect(screen.getByText('No task matches the filters.')).toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'Remove the filters' }))
    expect(titles()).toEqual(['a2'])
  })

  it('says there is no task where the unit has only a project with none', () => {
    show(withTickets([{ ref: 'new', children: [] }], []))
    expect(screen.getByText('No tasks')).toBeInTheDocument()
    expect(document.querySelector('.ut-tree')).toBeNull()
  })

  it('does not say there is none while a team has not answered, though its tree has no row', () => {
    // The answer holds the team `app` alone: nothing is known of the tasks of `site`.
    show(withTickets([{ ref: 'new', children: [] }], []), 'en', { ...oneTeam, units: [...oneTeam.units, unit('site', 'top', true)] })
    expect(document.querySelector('.ut-missing')).toHaveTextContent('Unit site')
    expect(screen.queryByText('No tasks')).not.toBeInTheDocument()
  })

  it('shows a page of the top rows and a page of a project’s tasks at a time', async () => {
    const user = userEvent.setup()
    const many = (prefix: string, count: number) => Array.from({ length: count }, (_, index) => ticket(`${prefix}${index}`, 'next'))
    show(withTickets([{ ref: 'big', children: many('c', PAGE + 2) }], many('a', PAGE)))
    // The project and the first of the tasks in none fill the first page of the top; the project shows its own first page.
    expect(titles()).toHaveLength(1 + PAGE + (PAGE - 1))
    await user.click(screen.getByRole('button', { name: '2 more' }))
    await user.click(screen.getByRole('button', { name: '1 more' }))
    expect(titles()).toHaveLength(1 + PAGE + 2 + PAGE)
  })

  it('says whose a task is for a screen reader, and that a priority is from the project', () => {
    show(withTickets([{ ref: 'p', children: [{ ...ticket('c1', 'next'), assignee: 'bob', effectivePriority: 'high' }] }], [{ ...ticket('a1', 'next'), priority: 'high', effectivePriority: 'high' }]))
    const child = screen.getByRole('button', { name: /c1/ })
    expect(within(child).getByText('Held by bob')).toBeInTheDocument()
    expect(within(child).getByRole('img', { name: 'Priority High (from the parent)' })).toBeInTheDocument()
    expect(within(screen.getByRole('button', { name: /a1/ })).getByRole('img', { name: 'Priority High' })).toBeInTheDocument()
  })

  it('opens a task and a project', async () => {
    const user = userEvent.setup()
    show()
    await user.click(screen.getByRole('button', { name: /Ask for a passkey on the sign-in page/ }))
    expect(screen.getByRole('heading', { name: 'Ask for a passkey on the sign-in page' })).toBeInTheDocument()
  })

  it('says its words in Japanese', () => {
    show(answer, 'ja')
    expect(screen.getByRole('button', { name: 'ツリー' })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'すべて' })).toBeInTheDocument()
  })
})
