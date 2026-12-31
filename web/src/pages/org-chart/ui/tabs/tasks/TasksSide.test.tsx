import sample from '../../../../../../../testdata/client/tickets.json' with { type: 'json' }
import org from '../../../../../../../testdata/orgchart.sample.json' with { type: 'json' }
import { act, fireEvent, render, screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { readOrgChart } from '@/api/orgChartAnswers'
import { readTickets } from '@/api/ticketsAnswers'
import { createTestNode } from '@/test/testDevice'
import { TabProviders } from './TabProviders'
import { TasksView } from './TasksView'
import { loadTaskParts } from './parts'

beforeAll(() => loadTaskParts())

const chart = readOrgChart(org)
const answer = readTickets(sample)
const task = () => screen.getByRole('button', { name: /Ask for a passkey on the sign-in page/ })

function show() {
  const node = createTestNode({ moreOrgs: false })
  const client = createApiClient((request) => node.handle(request))
  const page = (unit: string) => (
    <TabProviders client={client} locale="en">
      <TasksView chart={chart} unit={unit} answer={answer} />
    </TabProviders>
  )
  const { rerender } = render(page('app'))
  return (unit: string) => rerender(page(unit))
}

describe('a task beside the list', () => {
  it('replaces the open task and returns focus to the new row on Escape', async () => {
    const user = userEvent.setup()
    show()
    await user.click(task())
    const next = screen.getByRole('button', { name: /Fix the date on the invoice page/ })
    await user.click(next)
    expect(screen.queryByRole('heading', { level: 2, name: 'Ask for a passkey on the sign-in page' })).not.toBeInTheDocument()
    expect(document.querySelectorAll('.ut-detail')).toHaveLength(1)
    act(() => screen.getByRole('button', { name: 'Close the task' }).focus())
    await user.keyboard('{Escape}')
    expect(document.querySelector('.ut-detail')).toBeNull()
    await waitFor(() => expect(next).toHaveFocus())
  })

  it('focuses the marked row when clicking did not focus it', async () => {
    show()
    const row = task()
    fireEvent.click(row)
    expect(document.body).toHaveFocus()
    fireEvent.keyDown(document.body, { key: 'Escape' })
    expect(document.querySelector('.ut-detail')).toBeNull()
    await waitFor(() => expect(row).toHaveFocus())
  })

  it('closes when moving to another unit that includes the same task and stays closed on return', async () => {
    const user = userEvent.setup()
    const go = show()
    await user.click(task())
    expect(document.querySelector('.ut-detail')).not.toBeNull()
    go('dev')
    expect(task()).toBeInTheDocument()
    expect(document.querySelector('.ut-detail')).toBeNull()
    go('app')
    expect(document.querySelector('.ut-detail')).toBeNull()
  })
})
