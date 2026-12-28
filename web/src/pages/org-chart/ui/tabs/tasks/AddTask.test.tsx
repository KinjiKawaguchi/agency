import sample from '../../../../../../../testdata/client/tickets.json' with { type: 'json' }
import { render, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import type { OrgChart } from '@/api/clientApi'
import { readTickets, type OrgTicketsAnswer } from '@/api/ticketsAnswers'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { warmUnitPages } from '@/test/warmPages'
import { TabProviders } from './TabProviders'
import { TasksView } from './TasksView'

beforeAll(() => warmUnitPages())

const ADD = { name: 'Add a task' }
const node = () => createTestNode({ chart: 'sample', tickets: true, createTicket: true })
const frame = (): HTMLElement => document.querySelector<HTMLElement>('.unit-frame') as HTMLElement

type ChartUnit = OrgChart['units'][number]
const unit = (id: string, parent?: string, team = false): ChartUnit => ({ id, label: `Unit ${id}`, ...(parent === undefined ? {} : { parent }), ...(team ? { team: { node: 'https://alice.example' } } : {}), holds: { people: 0, agents: 0 } })
const oneTeam: OrgChart = { org: 'acme', label: 'Acme', version: 1, shape: 2, units: [unit('top'), unit('app', 'top', true)], members: [] }

describe('adding a task from a unit page', () => {
  it('is asked for inside the tasks tab, once, and the sheet opens', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/org/acme/app?tab=tasks', node: node(), enrolled: true })
    await screen.findByRole('button', ADD, { timeout: 5000 })
    expect(screen.getAllByRole('button', ADD)).toHaveLength(1)
    await user.click(within(frame()).getByRole('button', ADD))
    expect(await screen.findByRole('dialog', { name: 'New task' })).toBeInTheDocument()
  })

  it('is not left behind on the budget tab, nor put in the head of the page', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/org/acme/app?tab=tasks', node: createTestNode({ chart: 'sample', tickets: true, createTicket: true, budget: true }), enrolled: true })
    await screen.findByRole('button', ADD, { timeout: 5000 })
    const tabs = screen.getByRole('navigation', { name: /^Pages of / })
    await user.click(within(tabs).getByRole('link', { name: 'Budget' }))
    await waitFor(() => expect(within(tabs).getByRole('link', { name: 'Budget' })).toHaveAttribute('aria-current', 'page'))
    expect(screen.queryByRole('button', ADD)).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'New task' })).not.toBeInTheDocument()
  })

  /** The tab of a unit whose one team answered with no task, on a node that takes new tasks; `again` gives it another answer. */
  const showNone = () => {
    const answer = readTickets(sample)
    const team = answer.teams[0] as OrgTicketsAnswer['teams'][number]
    const testNode = createTestNode({ moreOrgs: false, tickets: true, createTicket: true })
    const client = createApiClient((request) => testNode.handle(request))
    const view = (given: OrgTicketsAnswer) => (
      <TabProviders client={client}>
        <TasksView chart={oneTeam} unit="top" answer={given} />
      </TabProviders>
    )
    const rendered = render(view({ ...answer, teams: [{ ...team, epics: [], withoutEpic: [] }] }))
    return { again: () => rendered.rerender(view(answer)) }
  }

  it('stands in the middle of a tab with no task', async () => {
    showNone()
    const add = await screen.findByRole('button', ADD, { timeout: 5000 })
    expect(add.parentElement).toContainElement(screen.getByText('No tasks'))
  })

  it('keeps what is typed when the first tasks arrive while the sheet is open', async () => {
    const user = userEvent.setup()
    const { again } = showNone()
    await user.click(await screen.findByRole('button', ADD, { timeout: 5000 }))
    const title = within(await screen.findByRole('dialog', { name: 'New task' })).getByLabelText('Title')
    await user.type(title, 'Write the changelog')
    again()
    expect(screen.queryByText('No tasks')).not.toBeInTheDocument()
    expect(within(screen.getByRole('dialog', { name: 'New task' })).getByLabelText('Title')).toHaveValue('Write the changelog')
  })
})
