import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import type { Me } from '@/api/clientApi'
import * as envelope from '@/device/envelope'
import { loadOutbox } from '@/entities/outbox'
import { openDecide } from '@/test/inboxMenus'
import { playPopovers } from '@/test/popovers'
import { refreshQueries, renderApp } from '@/test/render'
import { createTestNode, testKeyStore } from '@/test/testDevice'
import { PROPOSAL_OPEN } from '@/test/views'
import { warmInbox } from '@/test/warmPages'
import { HELD_MS } from './useHeldBack'

// Whoever leaves the inbox while an answer is being signed finds it on its way as they come back, and not as unsent.

beforeAll(() => warmInbox())
beforeEach(() => {
  playPopovers()
  vi.useFakeTimers({ shouldAdvanceTime: true })
})
afterEach(() => {
  vi.restoreAllMocks()
  vi.useRealTimers()
})

const PROPOSAL = 'Add a second frontend agent'
const NOT_SENT = /was not sent/
const PRESSED = 300
const pass = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms))

/** Answers the proposal one by one, leaves the inbox while the device signs, and comes back to the request. */
async function leaveWhileSigning() {
  const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime })
  const signWith = envelope.signEnvelope
  let sign: () => void = () => undefined
  let refuse: (why: Error) => void = () => undefined
  const device = new Promise<void>((resolve, reject) => {
    sign = resolve
    refuse = reject
  })
  const signing = vi.spyOn(envelope, 'signEnvelope').mockImplementationOnce(async (...args) => {
    await device
    return signWith(...args)
  })
  const node = createTestNode()
  const handle = node.handle.bind(node)
  let viewer: string | undefined
  vi.spyOn(node, 'handle').mockImplementation(async (request) => {
    const response = await handle(request)
    if (viewer === undefined || new URL(request.url).pathname !== '/api/me') return response
    const me = (await response.json()) as Me
    return Response.json({ ...me, account: { ...me.account, id: viewer } })
  })
  /** Another account signs in, as from another tab: the page stands, and reads who it is. */
  const signInAs = async (account: string): Promise<void> => {
    viewer = account
    await refreshQueries(['me'])
  }
  const { history } = renderApp({ path: PROPOSAL_OPEN, node, keyStore: testKeyStore() })
  await user.click(await screen.findByRole('button', { name: 'One by one' }))
  const run = within(await screen.findByRole('dialog', { name: 'One by one' }))
  for (let turn = 0; turn < 3 && run.queryByRole('heading', { level: 2, name: PROPOSAL }) === null; turn += 1) await user.click(await run.findByRole('button', { name: /^Skip/ }))
  await user.click(await run.findByRole('button', { name: 'Add a comment' }))
  await user.type(run.getByRole('textbox', { name: 'Comment' }), 'For two weeks.')
  await user.click(await run.findByRole('button', { name: /Approve/ }))
  await pass(PRESSED + HELD_MS)
  expect(signing).toHaveBeenCalledOnce()
  await act(async () => history.push('/talk'))
  await waitFor(() => expect(screen.queryByRole('region', { name: 'Inbox' })).not.toBeInTheDocument())
  await act(async () => history.push(PROPOSAL_OPEN))
  await screen.findByRole('region', { name: 'Inbox' })
  return { user, node, signInAs, sign: () => act(async () => sign()), refuse: () => act(async () => refuse(new Error('Declined'))) }
}

describe('an answer that is being signed as the inbox is left', () => {
  it('is on its way as the viewer comes back, and decided once it went out', async () => {
    const { node, sign } = await leaveWhileSigning()
    await pass(PRESSED)
    expect(screen.queryByText(NOT_SENT)).not.toBeInTheDocument()
    const card = within((await screen.findByText('Sending the decision')).closest('.sent-card') as HTMLElement)
    expect(card.getByText('Choice: “Approve”')).toBeVisible()
    expect(card.getByText('For two weeks.')).toBeVisible()
    expect(screen.queryByRole('button', { name: /^Decide/ })).not.toBeInTheDocument()
    // A reload would end the signing: only then was it not sent.
    expect(window.sessionStorage.getItem('agency.heldAnswers.alice')).toBe(JSON.stringify([PROPOSAL]))
    await sign()
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    expect(window.sessionStorage.getItem('agency.heldAnswers.alice')).toBeNull()
    expect(await screen.findByText('Decided on “Approve”')).toBeVisible()
    expect(screen.queryByText(NOT_SENT)).not.toBeInTheDocument()
  })

  it('is not among the requests to answer meanwhile, and its note stays though others are gone through', async () => {
    const { user, node, sign } = await leaveWhileSigning()
    await screen.findByText('Sending the decision')
    expect(screen.queryByRole('option', { name: new RegExp(PROPOSAL) })).not.toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'One by one' }))
    const run = within(await screen.findByRole('dialog', { name: 'One by one' }))
    expect(await run.findByText('2 left')).toBeInTheDocument()
    expect(window.sessionStorage.getItem('agency.heldAnswers.alice')).toBe(JSON.stringify([PROPOSAL]))
    await sign()
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    expect(run.getByText('2 left')).toBeInTheDocument()
  })

  it('is nothing to another account on the page, which has the request in its list', async () => {
    const { node, signInAs, sign } = await leaveWhileSigning()
    await screen.findByText('Sending the decision')
    await signInAs('bob')
    await waitFor(() => expect(screen.queryByText('Sending the decision')).not.toBeInTheDocument())
    expect(screen.queryByText('Choice: “Approve”')).not.toBeInTheDocument()
    expect(screen.queryByText('For two weeks.')).not.toBeInTheDocument()
    expect(await screen.findByRole('option', { name: new RegExp(PROPOSAL) })).toBeInTheDocument()
    await sign()
    // It is kept for its own account. The test waits for that: a signature that ends after it would go out in the next one.
    await waitFor(() => expect(loadOutbox().map((entry) => entry.kind === 'answer' && entry.envelope.body.account)).toEqual(['alice']))
    await pass(PRESSED)
    expect(screen.queryByText('Decided on “Approve”')).not.toBeInTheDocument()
    expect(node.decisions()).toHaveLength(0)
  })

  it('leaves the request open with its words and its choice where it did not go out, and says why', async () => {
    const { node, refuse } = await leaveWhileSigning()
    await screen.findByText('Sending the decision')
    await refuse()
    expect(await screen.findByText(`Answer to “${PROPOSAL}” — Could not send.`, { exact: false })).toBeVisible()
    expect(screen.queryByText('Sending the decision')).not.toBeInTheDocument()
    expect((await openDecide()).getByRole('checkbox', { name: /Approve/ })).toBeChecked()
    expect(screen.getByDisplayValue('For two weeks.')).toBeInTheDocument()
    expect(node.decisions()).toHaveLength(0)
    // It was said, so a reload does not say it again.
    expect(window.sessionStorage.getItem('agency.heldAnswers.alice')).toBeNull()
  })

  it('is told to its own account alone where it did not go out while another one is on the page, in whose note it never is', async () => {
    const { user, node, signInAs, refuse } = await leaveWhileSigning()
    await screen.findByText('Sending the decision')
    await signInAs('bob')
    await waitFor(() => expect(screen.queryByText('Sending the decision')).not.toBeInTheDocument())
    await user.click(await screen.findByRole('button', { name: 'One by one' }))
    await screen.findByRole('dialog', { name: 'One by one' })
    expect(window.sessionStorage.getItem('agency.heldAnswers.bob')).toBeNull()
    await refuse()
    await pass(PRESSED)
    expect(screen.queryByText(/Answer to/)).not.toBeInTheDocument()
    expect(screen.queryByText(NOT_SENT)).not.toBeInTheDocument()
    await signInAs('alice')
    expect(await screen.findByText(new RegExp(`${PROPOSAL}.*was not sent`))).toBeInTheDocument()
    expect(node.decisions()).toHaveLength(0)
  })
})
