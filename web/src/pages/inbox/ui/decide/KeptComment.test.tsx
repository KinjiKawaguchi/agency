/** What the browser keeps until the node takes it: a decision takes its request off the pile, a comment decides nothing and leaves it listed. */
import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { loadOutbox } from '@/entities/outbox'
import { openComments, openDecide, openFailedAnswer } from '@/test/inboxMenus'
import { pile } from '@/test/pile'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { warmInbox } from '@/test/warmPages'
import { PROPOSAL_OPEN } from '@/test/views'

beforeAll(() => warmInbox())

/** The sample request that is open first: one with options, so that words alone on it are a comment. */
const PROPOSAL = 'Add a second frontend agent'

/** The app on a node that answers a decision sent to it as `answer` does, so that the browser goes on keeping it. */
const renderKeeping = (answer: () => Promise<Response>) => {
  const node = createTestNode()
  const client = createApiClient(async (asked) => (asked.method === 'POST' && new URL(asked.url, 'http://mock.local').pathname.endsWith('/envelopes') ? answer() : node.handle(asked)))
  renderApp({ path: PROPOSAL_OPEN, node, client, enrolled: true })
}

const renderUntaken = () => renderKeeping(() => new Promise<Response>(() => {}))

const renderRefusing = () => renderKeeping(async () => new Response(JSON.stringify({ error: 'the node refused it' }), { status: 409, headers: { 'content-type': 'application/json' } }))

describe('what the browser keeps of a request until the node has it', () => {
  afterEach(() => window.localStorage.clear())

  it('leaves the request listed when it is a comment', async () => {
    const user = userEvent.setup()
    renderUntaken()
    await user.type((await openComments()).getByRole('textbox', { name: 'Comment' }), 'Can we start in December instead?')
    await user.click(screen.getByRole('button', { name: 'Send a comment' }))
    await waitFor(() => expect(loadOutbox()).toHaveLength(1))
    expect(await pile.findByText(PROPOSAL)).toBeInTheDocument()
  })

  it('keeps what was written since when a refused comment is discarded, behind the words of the comment', async () => {
    const user = userEvent.setup()
    renderRefusing()
    await user.type((await openComments()).getByRole('textbox', { name: 'Comment' }), 'The first comment.')
    await user.click(screen.getByRole('button', { name: 'Send a comment' }))
    await waitFor(() => expect(loadOutbox()[0]?.phase).toBe('failed'))
    await user.click(await pile.findByText(PROPOSAL))
    await user.type((await openComments()).getByRole('textbox', { name: 'Comment' }), 'What I wrote since.')
    const failed = await openFailedAnswer(PROPOSAL)
    expect(failed).toHaveTextContent('Discarding it gives back what you wrote.')
    await user.click(within(failed).getByRole('button', { name: `Discard: ${PROPOSAL}` }))
    await waitFor(() => expect(loadOutbox()).toEqual([]))
    expect(screen.getByRole('textbox', { name: 'Comment' })).toHaveValue('The first comment.\n\nWhat I wrote since.')
  })

  it('lists the request again where the node took the decision and still says that it waits, once that is read', async () => {
    const user = userEvent.setup()
    // The answer is held back until the request was seen to be off the pile: with one given at once, it is off for too short a time to be seen each time.
    let answer = (_: Response): void => undefined
    renderKeeping(() => new Promise((resolve) => (answer = resolve)))
    await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
    await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))
    await waitFor(() => expect(pile.queryByText(PROPOSAL)).not.toBeInTheDocument())
    expect(loadOutbox()).toHaveLength(1)
    answer(Response.json({}))
    await waitFor(() => expect(loadOutbox()).toEqual([]))
    expect(await pile.findByText(PROPOSAL)).toBeInTheDocument()
  })

  it('takes the request off the pile when it is a decision', async () => {
    const user = userEvent.setup()
    renderUntaken()
    await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
    await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))
    await waitFor(() => expect(loadOutbox()).toHaveLength(1))
    await waitFor(() => expect(pile.queryByText(PROPOSAL)).not.toBeInTheDocument())
  })
})
