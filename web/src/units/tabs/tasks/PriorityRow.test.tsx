import { cleanup, render, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '../../../api/client'
import type { ShownTicket } from '../../../api/ticketsAnswers'
import { createTestNode } from '../../../test/testDevice'
import { PriorityRow } from './PriorityRow'
import { TabProviders } from './TabProviders'

const ticket = (given: Partial<ShownTicket>): ShownTicket => ({ ref: 'app#20', title: 'Fix the sign-in link', status: 'next', prioritizeWith: 'app#20', pullRequests: [], ...given })

/** The row on a node that takes priority decisions, as the detail of a task (or a project, `isInProject` false) draws it. */
function show(shown: ShownTicket, isInProject: boolean, locale: 'en' | 'ja' = 'en') {
  window.localStorage.clear()
  const node = createTestNode({ moreOrgs: false, tickets: true, prioritize: true })
  const client = createApiClient(async (request) => node.handle(request))
  render(
    <TabProviders client={client} locale={locale}>
      <p data-testid="row">
        <PriorityRow org="acme" team="app" ticket={shown} isInProject={isInProject} />
      </p>
    </TabProviders>,
  )
  return node
}

const choiceNames = async (): Promise<string[]> => {
  const select = await screen.findByRole('combobox', { name: 'Priority' })
  await waitFor(() => expect(select).toBeEnabled())
  return within(select).getAllByRole('option').map((option) => option.textContent ?? '')
}

afterEach(cleanup)

describe('clearing a priority', () => {
  it('is offered for a task in a project that has a value of its own, as taking the project’s, and sends the choice none', async () => {
    const user = userEvent.setup()
    const node = show(ticket({ priority: 'low', effectivePriority: 'low' }), true)
    expect(await choiceNames()).toEqual(['Highest', 'High', 'Medium', 'Low', 'Deferred', 'Clear it (take the project’s)'])
    await user.selectOptions(screen.getByRole('combobox', { name: 'Priority' }), 'none')
    await waitFor(() => expect(node.envelopes()).toHaveLength(1))
    expect(node.envelopes()[0]?.body).toMatchObject({ kind: 'prioritize', org: 'acme', team: 'app', target: 'app#20', payload: { choice: 'none' } })
    expect(node.decisions()[0]).toMatchObject({ choice: 'none', choiceLabel: 'None' })
  })

  it('is offered for a project, or a task in no project, as clearing it, since there is nothing to take', async () => {
    show(ticket({ priority: 'high', effectivePriority: 'high' }), false)
    expect((await choiceNames()).at(-1)).toBe('Clear it')
  })

  it('is not offered where there is no value of its own to clear: none at all, or the project’s', async () => {
    show(ticket({}), true)
    expect(await choiceNames()).not.toContain('Clear it (take the project’s)')
    cleanup()
    show(ticket({ effectivePriority: 'high' }), true)
    expect(await choiceNames()).toEqual(['Highest', 'High', 'Medium', 'Low', 'Deferred'])
  })

  it('says its words in Japanese', async () => {
    show(ticket({ priority: 'low', effectivePriority: 'low' }), true, 'ja')
    const select = await screen.findByRole('combobox', { name: '優先度' })
    await waitFor(() => expect(select).toBeEnabled())
    expect(within(select).getByRole('option', { name: '外す（プロジェクトに従う）' })).toBeInTheDocument()
    cleanup()
    show(ticket({ priority: 'low', effectivePriority: 'low' }), false, 'ja')
    expect(within(await screen.findByRole('combobox', { name: '優先度' })).getByRole('option', { name: '外す' })).toBeInTheDocument()
  })
})

describe('work that is not handed out', () => {
  it('says so when its priority is deferred, its own or its project’s, or when it has none', async () => {
    for (const given of [{ priority: 'deferred', effectivePriority: 'deferred' }, { effectivePriority: 'deferred' }, {}] as const) {
      show(ticket(given), true)
      expect(await within(screen.getByTestId('row')).findByText('Not handed out')).toBeInTheDocument()
      cleanup()
    }
  })

  it('says nothing of it for work that is handed out, or a priority the page does not know', async () => {
    for (const given of [{ priority: 'low', effectivePriority: 'low' }, { effectivePriority: 'highest' }, { effectivePriority: 'unknown' }] as const) {
      show(ticket(given), true)
      await screen.findByRole('combobox', { name: 'Priority' })
      expect(within(screen.getByTestId('row')).queryByText('Not handed out')).not.toBeInTheDocument()
      cleanup()
    }
  })

  it('says so in Japanese', async () => {
    show(ticket({}), false, 'ja')
    expect(await screen.findByText('配られません')).toBeInTheDocument()
  })
})
