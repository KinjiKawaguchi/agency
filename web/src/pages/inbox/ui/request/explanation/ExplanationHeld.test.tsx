import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { openComments, openDecide } from '@/test/inboxMenus'
import { refreshQueries, renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { warmInbox } from '@/test/warmPages'
import { PROPOSAL_OPEN } from '@/test/views'

beforeAll(() => warmInbox())

// "A replaced explanation is shown before the owner signs" (protocol.md, "Rich requests"): the runtime may replace the explanation while a request is open, and the signature does
// not cover what the owner read. While it is not the one the owner was shown, nothing sends; picking and typing stay; the first send after it is read is confirmed whatever the
// setting says. The iPhone does the same, with the same words.
const PROPOSAL = 'Add a second frontend agent'
const PROPOSAL_ID = 'r-20261124-113000-c3d4'
const CHANGED = 'The contents differ from what you read. Read them again to be able to decide.'

/** A node whose view of the proposal's explanation can be replaced after the page has read it. */
function nodeWithReplaceableExplanation() {
  const node = createTestNode({ richRequests: true })
  const handle = node.handle.bind(node)
  let summary: string | undefined
  const replaced = (value: unknown): unknown => {
    if (Array.isArray(value)) return value.map(replaced)
    if (typeof value !== 'object' || value === null) return value
    const object = value as Record<string, unknown>
    const next = Object.fromEntries(Object.entries(object).map(([key, inside]) => [key, replaced(inside)]))
    return object['id'] === PROPOSAL_ID && typeof object['explanation'] === 'object' && summary !== undefined ? { ...next, explanation: { ...(object['explanation'] as object), summary } } : next
  }
  vi.spyOn(node, 'handle').mockImplementation(async (request) => {
    const response = await handle(request)
    if (summary === undefined || !/\/view$/.test(new URL(request.url).pathname)) return response
    return new Response(JSON.stringify(replaced(await response.json())), { status: response.status, headers: response.headers })
  })
  return {
    node,
    replaceBy: async (next: string) => {
      summary = next
      await refreshQueries()
    },
  }
}

async function openWithAnOptionPicked(confirmBefore = false) {
  const user = userEvent.setup()
  const { node, replaceBy } = nodeWithReplaceableExplanation()
  renderApp({ path: PROPOSAL_OPEN, node, enrolled: true, confirmBefore })
  await screen.findByRole('heading', { level: 2, name: PROPOSAL })
  await waitFor(() => expect(document.querySelector('.inbox-explanation')).not.toBeNull())
  await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
  return { user, node, replaceBy }
}

const decide = () => screen.getByRole('button', { name: 'Decide with “Approve”' })

describe('an explanation beside another page', () => {
  it('closes the confirmation on replacement and sends only after the new reading is acknowledged and confirmed', async () => {
    const user = userEvent.setup()
    const { node, replaceBy } = nodeWithReplaceableExplanation()
    renderApp({ path: '/talk?request=acme:app:' + PROPOSAL_ID, node, enrolled: true, confirmBefore: true })
    await screen.findByRole('heading', { name: PROPOSAL })
    await waitFor(() => expect(document.querySelector('.inbox-explanation')).not.toBeNull())
    await user.click(await screen.findByRole('checkbox', { name: /Approve/ }))
    await user.click(decide())
    await screen.findByRole('alertdialog')
    await replaceBy('Decide this instead.')
    await screen.findByText(CHANGED)
    expect(screen.queryByRole('alertdialog')).toBeNull()
    expect(decide()).toBeDisabled()
    expect(node.decisions()).toHaveLength(0)
    await user.click(screen.getByRole('button', { name: 'I have read it' }))
    await user.click(decide())
    const dialog = await screen.findByRole('alertdialog', { name: 'Decide on “Approve”?' })
    await user.click(within(dialog).getByRole('button', { name: 'Decide' }))
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    expect(await screen.findByText('Decided on “Approve”')).toBeVisible()
  })
})

describe('an explanation that was replaced after the owner opened the request', () => {
  it('says so in the head, closes the menu, draws the new one, holds what sends, and leaves picking and typing', async () => {
    const { user, replaceBy } = await openWithAnOptionPicked()
    expect(screen.queryByText(CHANGED)).toBeNull()
    expect(decide()).toBeEnabled()
    await replaceBy('Decide this instead.')
    const note = await screen.findByText(CHANGED)
    const explained = await screen.findByText('Decide this instead.')
    expect(explained).toBeVisible()
    expect(note.compareDocumentPosition(explained) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
    expect(screen.queryByRole('dialog')).toBeNull()
    await user.type((await openComments()).getByRole('textbox', { name: 'Comment' }), 'A note.')
    expect(screen.getByRole('button', { name: 'Send a comment' })).toBeDisabled()
    const box = await openDecide()
    expect(decide()).toBeDisabled()
    await user.click(box.getByRole('checkbox', { name: /Reject/ }))
    expect(box.getByRole('checkbox', { name: /Reject/ })).toBeChecked()
    expect(box.getByRole('button', { name: 'Decide with “Reject”' })).toBeDisabled()
  })

  it('sends nothing from the keyboard while it is held, and asks nothing', async () => {
    const { user, node, replaceBy } = await openWithAnOptionPicked()
    await replaceBy('Decide this instead.')
    await screen.findByText(CHANGED)
    await user.keyboard('{Meta>}{Enter}{/Meta}')
    expect(node.decisions()).toHaveLength(0)
    expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument()
  })

  it('lets the owner send once they have read it, and asks first even when the confirmation is off, only that once', async () => {
    const { user, node, replaceBy } = await openWithAnOptionPicked()
    await replaceBy('Decide this instead.')
    await user.click(await screen.findByRole('button', { name: 'I have read it' }))
    expect(screen.queryByText(CHANGED)).toBeNull()
    await openDecide()
    expect(decide()).toBeEnabled()
    await user.click(decide())
    const sheet = await screen.findByRole('alertdialog', { name: 'Decide on “Approve”?' })
    expect(node.decisions()).toHaveLength(0)
    // Cancelled: what is asked is the owner's setting again, which is off here, so the next press sends.
    await user.click(within(sheet).getByRole('button', { name: 'Cancel' }))
    await waitFor(() => expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument())
    await openDecide()
    await user.click(decide())
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument()
  })

  it('sends nothing from the keyboard while that confirmation is open: only its button signs', async () => {
    const { user, node, replaceBy } = await openWithAnOptionPicked()
    await replaceBy('Decide this instead.')
    await user.click(await screen.findByRole('button', { name: 'I have read it' }))
    await openDecide()
    await user.click(decide())
    const sheet = await screen.findByRole('alertdialog', { name: 'Decide on “Approve”?' })
    await user.keyboard('{Meta>}{Enter}{/Meta}')
    await new Promise((resolve) => setTimeout(resolve, 100))
    expect(node.decisions()).toHaveLength(0)
    expect(sheet).toBeInTheDocument()
    await user.click(within(sheet).getByRole('button', { name: 'Decide' }))
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
  })

  it('confirms a comment too, the first time after it was read', async () => {
    const { user, node, replaceBy } = await openWithAnOptionPicked()
    await user.type((await openComments()).getByRole('textbox', { name: 'Comment' }), 'A question.')
    await replaceBy('Decide this instead.')
    await user.click(await screen.findByRole('button', { name: 'I have read it' }))
    await user.click(screen.getByRole('button', { name: 'Send a comment' }))
    const sheet = await screen.findByRole('alertdialog', { name: 'Send this?' })
    expect(sheet.querySelector('.confirm-note')).toHaveTextContent(/^A question\.$/)
    await user.click(within(sheet).getByRole('button', { name: 'Send a comment' }))
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    expect(node.decisions()[0]).toMatchObject({ text: 'A question.' })
    expect(node.decisions()[0]).not.toHaveProperty('choice')
  })

  it('does not sign on what was confirmed under an explanation that was replaced meanwhile: the confirmation closes and the note is what is left', async () => {
    const { user, node, replaceBy } = await openWithAnOptionPicked(true)
    await user.click(decide())
    await screen.findByRole('alertdialog', { name: 'Decide on “Approve”?' })
    await replaceBy('Decide this instead.')
    await waitFor(() => expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument())
    expect(await screen.findByText(CHANGED)).toBeVisible()
    expect(node.decisions()).toHaveLength(0)
  })

  it('says nothing when the explanation is read again and has not changed', async () => {
    const { replaceBy } = await openWithAnOptionPicked()
    await act(async () => replaceBy('Decide whether a second frontend agent works on the web client for two weeks.'))
    expect(screen.queryByText(CHANGED)).toBeNull()
    expect(decide()).toBeEnabled()
  })
})

describe('a revised explanation in One by one', () => {
  it('ends a pending confirmation on a second revision and requires a fresh choice before signing', async () => {
    const user = userEvent.setup()
    const { node, replaceBy } = nodeWithReplaceableExplanation()
    renderApp({ path: '/desk', node, enrolled: true, confirmBefore: false })
    await user.click(await screen.findByRole('button', { name: 'One by one' }))
    const run = within(await screen.findByRole('dialog', { name: 'One by one' }))
    for (let turn = 0; turn < 3 && run.queryByRole('heading', { name: PROPOSAL }) === null; turn += 1) await user.click(await run.findByRole('button', { name: /^Skip/ }))
    await run.findByRole('heading', { name: PROPOSAL })
    await waitFor(() => expect(document.querySelector('.run .inbox-explanation')).not.toBeNull())
    await replaceBy('A second explanation.')
    await user.click(await run.findByRole('button', { name: 'I have read it' }))
    await user.click(await run.findByRole('button', { name: /Approve/ }))
    await screen.findByRole('alertdialog')
    await replaceBy('A third explanation.')
    await run.findByText(CHANGED)
    expect(screen.queryByRole('alertdialog')).toBeNull()
    await user.click(await run.findByRole('button', { name: 'I have read it' }))
    expect(screen.queryByRole('alertdialog')).toBeNull()
    await user.click(await run.findByRole('button', { name: /Approve/ }))
    await screen.findByRole('alertdialog')
    expect(node.decisions()).toHaveLength(0)
  })
})
