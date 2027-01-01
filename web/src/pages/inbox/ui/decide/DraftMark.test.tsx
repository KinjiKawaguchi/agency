import { screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { loadOutbox } from '@/entities/outbox'
import { openComments, openDecide } from '@/test/inboxMenus'
import { pile } from '@/test/pile'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { warmInbox } from '@/test/warmPages'
import { PROPOSAL_OPEN } from '@/test/views'

beforeAll(() => warmInbox())

// A draft lies in a place that is closed when the request is opened (the comments, the menu to decide): the button of that place says that it waits, and the other one does not.

const PROPOSAL = 'acme:app:r-20261124-113000-c3d4'
const WAITS = 'What you chose or wrote here is not sent yet.'
const keep = (draft: { text: string; choice: string | null }): void => window.sessionStorage.setItem('agency.drafts.alice', JSON.stringify([[PROPOSAL, draft]]))
const comments = () => screen.findByRole('button', { name: /^Add a comment/ })
/** The button of the head: the box in the menu has one of the same name for a request that is answered with words. */
const decide = () => screen.findByRole('button', { name: 'Decide' })
const marks = () => document.querySelectorAll('.draft-mark')

/** The app on a node that never answers what is sent to it: the browser keeps a comment, and its request stays in the list. (The sample node takes a request off its list with any answer.) */
const renderUntaken = () => {
  const node = createTestNode()
  const client = createApiClient(async (asked) => (asked.method === 'POST' && new URL(asked.url, 'http://mock.local').pathname.endsWith('/envelopes') ? new Promise<Response>(() => {}) : node.handle(asked)))
  renderApp({ path: PROPOSAL_OPEN, node, client, enrolled: true })
}

describe('the mark of a draft that waits', () => {
  it('is on the button of the comments for words with no option chosen, and goes while the comments are open, which hold the words', async () => {
    keep({ text: 'Start next week.', choice: null })
    const user = userEvent.setup()
    renderApp({ path: PROPOSAL_OPEN })
    expect(await comments()).toHaveAccessibleDescription(WAITS)
    expect(await decide()).not.toHaveAccessibleDescription(WAITS)
    expect(marks()).toHaveLength(1)
    const drawer = await openComments()
    expect(drawer.getByRole('textbox', { name: 'Comment' })).toHaveValue('Start next week.')
    expect(marks()).toHaveLength(0)
    await user.click(await comments())
    expect(await comments()).toHaveAccessibleDescription(WAITS)
  })

  it('is on the button to decide for an option chosen, with or without words, and goes while the menu is open, which holds both', async () => {
    keep({ text: 'Fine.', choice: 'approve' })
    renderApp({ path: PROPOSAL_OPEN })
    expect(await decide()).toHaveAccessibleDescription(WAITS)
    expect(await comments()).not.toHaveAccessibleDescription(WAITS)
    const box = await openDecide()
    expect(box.getByRole('checkbox', { name: /Approve/ })).toBeChecked()
    expect(box.getByRole('textbox', { name: /^Comment/ })).toHaveValue('Fine.')
    expect(marks()).toHaveLength(0)
  })

  it('is not there with nothing written and nothing chosen, and goes once the draft is sent', async () => {
    const user = userEvent.setup()
    renderUntaken()
    await comments()
    expect(marks()).toHaveLength(0)
    await user.type((await openComments()).getByRole('textbox', { name: 'Comment' }), 'Go.')
    await user.click(screen.getByRole('button', { name: 'Send a comment' }))
    await waitFor(() => expect(loadOutbox()).toHaveLength(1))
    // The next request is open: back to the one the comment was on.
    await user.click(await pile.findByText('Add a second frontend agent'))
    await screen.findByRole('heading', { level: 2, name: 'Add a second frontend agent' })
    expect((await openComments()).getByRole('textbox', { name: 'Comment' })).toHaveValue('')
    // The mark is looked for with the comments closed: open, they have none in any case.
    await user.click(await comments())
    expect(await comments()).toHaveAttribute('aria-pressed', 'false')
    expect(await comments()).not.toHaveAccessibleDescription(WAITS)
    expect(marks()).toHaveLength(0)
  })
})
