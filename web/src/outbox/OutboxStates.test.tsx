import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient, SIGN_IN_AGAIN } from '../api/client'
import type { createMockNode } from '../mock/node'
import { handledNow, openDecide, openFailedAnswer } from '@/test/inboxMenus'
import { refreshQueries, renderApp } from '../test/render'
import { createTestNode } from '../test/testDevice'
import { ENVELOPE_MAX_AGE_SECONDS } from './expiry'
import type { KeptDecision } from './entry'
import { loadOutbox, OUTBOX_STORAGE_KEY } from './storage'
import { warmInbox } from '../test/warmPages'
import { PROPOSAL_OPEN } from '@/test/views'

beforeAll(() => warmInbox())

// The states of a decision that is kept until the node has it, as the owner reads them in the inbox. Their names are the ones the
// iPhone and Android suites use: retrying, refused (home node), expired, sign-in paused (one row, several rows). "Refused later (team)" is the log's own row (RecentDecisions.test.tsx),
// and "unconfirmed" and "not reached" are never drawn on the web (`unconfirmedWords.test.ts` keeps the words one).

const PROPOSAL = 'Add a second frontend agent'
const SIGNED_OUT = 'Your sign-in expired. Sign in again and this decision is sent.'
const isEnvelope = (request: Request): boolean => request.method === 'POST' && new URL(request.url, 'http://mock.local').pathname.endsWith('/envelopes')
const json = (status: number, body: unknown): Response => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })
const recent = (): HTMLElement => {
  const group = handledNow()
  if (group === null) throw new Error('Nothing was handled.')
  return group
}
const keptDecision = (): KeptDecision => loadOutbox()[0] as KeptDecision
const rows = (): HTMLElement[] => within(recent()).queryAllByRole('listitem').filter((row) => row.classList.contains('is-kept'))

/** A client for a mock node: a decision is answered as `answer` says (a number of the try and the request), and, once `signedOut` is set, every call is the node asking to sign in again. */
function clientWith(node: ReturnType<typeof createMockNode>, answer: (attempt: number) => Response | Promise<Response> | undefined) {
  let attempts = 0
  const state = { signedOut: false }
  const client = createApiClient(async (request) => {
    if (state.signedOut) return json(401, { error: SIGN_IN_AGAIN })
    if (!isEnvelope(request)) return node.handle(request)
    attempts += 1
    return (await answer(attempts)) ?? node.handle(request)
  }, undefined, { confirmAfterMs: 0 })
  return { client, state, attempts: () => attempts }
}

async function approve(user: ReturnType<typeof userEvent.setup>) {
  await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
  await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))
}

describe('state: expired (a decision signed more than seven days ago)', () => {
  /** A decision kept while the connection is lost, then read again in a page opened later: the stored one, its time set `days` days and `seconds` seconds back and its wait over. */
  async function keptFor(days: number, seconds = 0, locale: 'en' | 'ja' = 'en') {
    const user = userEvent.setup()
    const node = createTestNode()
    const lost = clientWith(node, () => Promise.reject(new TypeError('Failed to fetch')))
    const first = renderApp({ path: PROPOSAL_OPEN, node, client: lost.client, enrolled: true })
    await approve(user)
    await waitFor(() => expect(loadOutbox()[0]?.phase).toBe('retrying'))
    first.unmount()
    const kept = keptDecision()
    const madeAt = new Date(Date.now() - (days * 86_400 + seconds) * 1000).toISOString().replace(/\.\d+Z$/, 'Z')
    window.localStorage.setItem(OUTBOX_STORAGE_KEY, JSON.stringify([{ ...kept, nextAt: new Date(Date.now() - 1000).toISOString(), envelope: { ...kept.envelope, body: { ...kept.envelope.body, at: madeAt } } }]))
    const later = clientWith(node, () => undefined)
    renderApp({ path: PROPOSAL_OPEN, node, client: later.client, enrolled: true, locale })
    return { user, node, later }
  }

  it('shows the signature age and a discard-first action without asking the node', async () => {
    const { user, later } = await keptFor(8)
    await waitFor(() => expect(loadOutbox()[0]?.phase).toBe('failed'))
    expect(await screen.findByRole('option', { name: /Add a second frontend agent.*Could not be sent/ })).toBeInTheDocument()
    const receipt = within(screen.getByRole('article', { name: PROPOSAL }))
    expect(receipt.getByText('This decision was signed more than seven days ago. Discard it and decide again.')).toBeInTheDocument()
    expect(receipt.queryByText(/refused/i)).not.toBeInTheDocument()
    // No reason is kept or told: no node refused it, and the lost connection it waited with is not its end.
    expect(receipt.queryByText('Failed to fetch')).not.toBeInTheDocument()
    expect(loadOutbox()[0]?.reason).toBeUndefined()
    expect(receipt.queryByRole('button', { name: 'Retry' })).not.toBeInTheDocument()
    expect(later.attempts()).toBe(0)
    expect(loadOutbox()[0]?.isExpired).toBe(true)
    await user.click(receipt.getByRole('button', { name: 'Decide again' }))
    expect(loadOutbox()).toHaveLength(0)
  })

  it('is sent when it is a few seconds inside the limit: the limit is the protocol’s, counted in whole seconds (the node, which this stored copy’s changed time no longer matches, then answers for itself)', async () => {
    const { later } = await keptFor(0, ENVELOPE_MAX_AGE_SECONDS - 5)
    await waitFor(() => expect(later.attempts()).toBe(1))
    await waitFor(() => expect(loadOutbox()[0]?.phase).toBe('failed'))
    expect(loadOutbox()[0]?.isExpired).toBeUndefined()
    await screen.findByRole('button', { name: 'Decide again' })
    expect(screen.getByRole('article', { name: PROPOSAL })).not.toHaveTextContent('signed more than seven days ago')
  })

  it('says it in Japanese', async () => {
    await keptFor(8, 0, 'ja')
    expect(await screen.findByText('署名から 7 日を過ぎています。破棄して、もう一度決めてください。')).toBeInTheDocument()
  })
})

describe('state: sign-in paused', () => {
  it('says of one decision that waits alone why, in place of when the next try is, and sends it once the sign-in is back', async () => {
    const user = userEvent.setup()
    const node = createTestNode()
    const { client, state, attempts } = clientWith(node, () => Promise.reject(new TypeError('Failed to fetch')))
    renderApp({ path: PROPOSAL_OPEN, node, client, enrolled: true })
    await approve(user)
    await waitFor(() => expect(loadOutbox()[0]?.phase).toBe('retrying'))
    state.signedOut = true
    await act(async () => {
      await client.me().catch(() => undefined)
    })
    await waitFor(() => expect(rows()[0]).toHaveTextContent(SIGNED_OUT))
    expect(rows()[0]).not.toHaveTextContent('Next try')
    expect(within(recent()).queryByRole('status')).not.toBeInTheDocument()
    expect(screen.queryByText('Sign in again', { exact: false, selector: '.decided-pause' })).not.toBeInTheDocument()
    expect(attempts()).toBe(1)
  })

  it('says it once for decisions that wait together, at the head of the group, and on no row', async () => {
    const user = userEvent.setup()
    const node = createTestNode()
    const { client, state } = clientWith(node, () => Promise.reject(new TypeError('Failed to fetch')))
    const { unmount } = renderApp({ path: PROPOSAL_OPEN, node, client, enrolled: true })
    await approve(user)
    await waitFor(() => expect(loadOutbox()).toHaveLength(1))
    // A second decision kept beside it: the same, made for another request.
    unmount()
    const first = keptDecision()
    window.localStorage.setItem(OUTBOX_STORAGE_KEY, JSON.stringify([first, { ...first, id: 'second', itemKey: 'acme:app:second', itemTitle: 'A second request', envelope: { ...first.envelope, body: { ...first.envelope.body, id: 'second' } } }]))
    renderApp({ path: PROPOSAL_OPEN, node, client, enrolled: true })
    await waitFor(() => expect(rows()).toHaveLength(2))
    state.signedOut = true
    await act(async () => {
      await client.me().catch(() => undefined)
    })
    await waitFor(() => expect(within(recent()).getByRole('status')).toHaveTextContent(SIGNED_OUT))
    expect(within(recent()).getAllByText(SIGNED_OUT)).toHaveLength(1)
    expect(rows()).toHaveLength(2)
    for (const row of rows()) {
      expect(row).not.toHaveTextContent('Sign in again')
      expect(row).not.toHaveTextContent('Next try')
    }
  })

  it('is said by the decision that waits, not by one that has stopped: the stopped one keeps its own words, and the waiting one stands alone', async () => {
    const user = userEvent.setup()
    const node = createTestNode()
    const { client, state } = clientWith(node, () => Promise.reject(new TypeError('Failed to fetch')))
    const { unmount } = renderApp({ path: PROPOSAL_OPEN, node, client, enrolled: true })
    await approve(user)
    await waitFor(() => expect(loadOutbox()).toHaveLength(1))
    unmount()
    const waiting = keptDecision()
    const stopped = { ...waiting, id: 'second', itemKey: 'acme:app:second', itemTitle: 'A second request', phase: 'failed', reason: 'The node refused it.', envelope: { ...waiting.envelope, body: { ...waiting.envelope.body, id: 'second' } } }
    window.localStorage.setItem(OUTBOX_STORAGE_KEY, JSON.stringify([waiting, stopped]))
    renderApp({ path: PROPOSAL_OPEN, node, client, enrolled: true })
    const stoppedRow = await openFailedAnswer('A second request')
    await waitFor(() => expect(rows()).toHaveLength(1))
    state.signedOut = true
    await act(async () => {
      await client.me().catch(() => undefined)
    })
    await waitFor(() => expect(within(recent()).getAllByText(SIGNED_OUT)).toHaveLength(1))
    expect(within(recent()).queryByRole('status')).not.toBeInTheDocument()
    const waitingRow = rows().find((row) => row.textContent?.includes(PROPOSAL))
    expect(waitingRow).toHaveTextContent(SIGNED_OUT)
    expect(stoppedRow).not.toHaveTextContent('Sign in again')
    expect(stoppedRow).toHaveTextContent('The node refused the decision.')
  })

  it('is not said while the sign-in holds, whatever the decisions wait for', async () => {
    const user = userEvent.setup()
    const node = createTestNode()
    const { client } = clientWith(node, () => Promise.reject(new TypeError('Failed to fetch')))
    renderApp({ path: PROPOSAL_OPEN, node, client, enrolled: true })
    await approve(user)
    await waitFor(() => expect(rows()[0]).toHaveTextContent('Next try'))
    expect(screen.queryByText(SIGNED_OUT)).not.toBeInTheDocument()
    await refreshQueries()
  })
})
