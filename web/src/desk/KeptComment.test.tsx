/** What the browser keeps until the node takes it: a decision takes its request off the pile, a comment decides nothing and leaves it listed. */
import { screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '../api/client'
import { loadOutbox } from '../outbox/storage'
import { pile } from '../test/pile'
import { renderApp } from '../test/render'
import { createTestNode } from '../test/testDevice'

/** The sample request that is open first: one with options, so that words alone on it are a comment. */
const PROPOSAL = 'Add a second frontend agent'

/** A node that never answers a decision sent to it, so that the browser goes on keeping it. */
const renderUntaken = () => {
  const node = createTestNode()
  const client = createApiClient(async (asked) =>
    asked.method === 'POST' && new URL(asked.url, 'http://mock.local').pathname.endsWith('/envelopes') ? new Promise<Response>(() => {}) : node.handle(asked),
  )
  renderApp({ path: '/desk', node, client, enrolled: true })
}

describe('what the browser keeps of a request until the node has it', () => {
  afterEach(() => window.localStorage.clear())

  it('leaves the request listed when it is a comment', async () => {
    const user = userEvent.setup()
    renderUntaken()
    await user.type(await screen.findByLabelText(/^Comment/), 'Can we start in December instead?')
    await user.click(screen.getByRole('button', { name: 'Send a comment' }))
    await waitFor(() => expect(loadOutbox()).toHaveLength(1))
    expect(await pile.findByText(PROPOSAL)).toBeInTheDocument()
  })

  it('takes the request off the pile when it is a decision', async () => {
    const user = userEvent.setup()
    renderUntaken()
    await user.click(await screen.findByRole('checkbox', { name: /Approve/ }))
    await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))
    await waitFor(() => expect(loadOutbox()).toHaveLength(1))
    await waitFor(() => expect(pile.queryByText(PROPOSAL)).not.toBeInTheDocument())
  })
})
