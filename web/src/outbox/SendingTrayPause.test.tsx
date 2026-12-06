import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient, SIGN_IN_AGAIN } from '../api/client'
import { renderApp } from '../test/render'
import { createTestNode } from '../test/testDevice'
import { warmUnitPages } from '../test/warmPages'
import type { KeptDecision } from './entry'
import { loadOutbox, OUTBOX_STORAGE_KEY } from './storage'

// State: sign-in paused, in the sending tray (a task's priority is a decision with no request to leave): said once at the head for decisions that wait together, on the row for one alone.
beforeAll(() => warmUnitPages(['tasks']))

const SIGNED_OUT = 'Your sign-in expired. Sign in again and this decision is sent.'
const isEnvelope = (request: Request): boolean => request.method === 'POST' && new URL(request.url, 'http://mock.local').pathname.endsWith('/envelopes')
const json = (status: number, body: unknown): Response => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })
const SECOND = 'Try a dark theme'
const TASKS = '/org/acme/app?tab=tasks'

/** Picks Low as the priority of the task with this title, in its detail on the unit's Tasks tab, and goes back to the list. */
async function prioritizeLow(user: ReturnType<typeof userEvent.setup>, title: string): Promise<void> {
  await user.click(await screen.findByRole('button', { name: new RegExp(title) }, { timeout: 5000 }))
  const properties = within(await screen.findByRole('complementary', { name: 'Properties' }))
  await user.selectOptions(await properties.findByRole('combobox', { name: 'Priority' }), 'low')
  await user.click(screen.getByRole('button', { name: /^‹ / }))
}

async function waitingOnSignIn(titles: readonly string[]) {
  const user = userEvent.setup()
  const node = createTestNode({ chart: 'sample', tickets: true, prioritize: true })
  const state = { signedOut: false }
  const client = createApiClient(async (request) => {
    if (state.signedOut) return json(401, { error: SIGN_IN_AGAIN })
    return isEnvelope(request) ? Promise.reject(new TypeError('Failed to fetch')) : node.handle(request)
  }, undefined, { confirmAfterMs: 0 })
  renderApp({ path: TASKS, node, client, enrolled: true })
  for (const [index, title] of titles.entries()) {
    await prioritizeLow(user, title)
    await waitFor(() => expect(loadOutbox()).toHaveLength(index + 1))
  }
  await waitFor(() => expect(loadOutbox().every((entry) => entry.phase === 'retrying')).toBe(true))
  const tray = within(await screen.findByRole('region', { name: 'Sending decisions' }))
  expect(tray.getAllByText(/Not sent yet\. Next try/)).toHaveLength(titles.length)
  state.signedOut = true
  await act(async () => {
    await client.me().catch(() => undefined)
  })
  return tray
}

describe('state: expired, in the sending tray', () => {
  it('says a priority signed more than seven days ago is not sent, with the sentence of the inbox and no reason', async () => {
    const user = userEvent.setup()
    const node = createTestNode({ chart: 'sample', tickets: true, prioritize: true })
    const lost = createApiClient(async (request) => (isEnvelope(request) ? Promise.reject(new TypeError('Failed to fetch')) : node.handle(request)))
    const first = renderApp({ path: TASKS, node, client: lost, enrolled: true })
    await prioritizeLow(user, 'Fix the date on the invoice page')
    await waitFor(() => expect(loadOutbox()[0]?.phase).toBe('retrying'))
    first.unmount()
    const [kept] = loadOutbox() as [KeptDecision]
    const madeAt = new Date(Date.now() - 8 * 86_400_000).toISOString().replace(/\.\d+Z$/, 'Z')
    window.localStorage.setItem(OUTBOX_STORAGE_KEY, JSON.stringify([{ ...kept, nextAt: new Date(Date.now() - 1000).toISOString(), envelope: { ...kept.envelope, body: { ...kept.envelope.body, at: madeAt } } }]))
    renderApp({ path: TASKS, node, enrolled: true })
    const tray = within(await screen.findByRole('region', { name: 'Sending decisions' }))
    expect(await tray.findByText('This decision was signed more than seven days ago. Discard it and decide again.')).toBeInTheDocument()
    expect(tray.queryByText('Failed to fetch')).not.toBeInTheDocument()
    expect(tray.queryByRole('button', { name: /^Send again/ })).not.toBeInTheDocument()
    expect(tray.getByRole('button', { name: /^Discard/ })).toBeInTheDocument()
  })
})

describe('state: sign-in paused, in the sending tray', () => {
  it('says why on the row of a decision that waits alone, in place of when the next try is', async () => {
    const tray = await waitingOnSignIn(['Fix the date on the invoice page'])
    await waitFor(() => expect(tray.getByText(SIGNED_OUT)).toBeInTheDocument())
    expect(tray.queryByText(/Next try/)).not.toBeInTheDocument()
    expect(tray.queryByRole('status')).not.toBeInTheDocument()
  })

  it('says it once at the head of the tray for decisions that wait together, and on no row', async () => {
    const tray = await waitingOnSignIn(['Fix the date on the invoice page', SECOND])
    await waitFor(() => expect(tray.getByRole('status')).toHaveTextContent(SIGNED_OUT))
    expect(tray.getAllByText(SIGNED_OUT)).toHaveLength(1)
    expect(tray.queryByText(/Next try/)).not.toBeInTheDocument()
    expect(tray.getAllByRole('listitem')).toHaveLength(2)
  })
})
