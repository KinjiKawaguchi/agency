import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '../api/client'
import { OUTBOX_STORAGE_KEY } from '../outbox/storage'
import { refreshQueries, renderApp } from '../test/render'
import { createTestNode, decideAsTestDevice } from '../test/testDevice'
import { priorityAnswer } from '../units/tabs/tasks/priorityDecision'

const DATE_TICKET = 'Fix the date on the invoice page'
const picker = (title: string) => screen.findByRole('combobox', { name: `Priority of ${title}` })
/** The names of the priority pickers on the page (the page has other selects: the theme and the language). */
const pickers = () => screen.queryAllByRole('combobox').flatMap((one) => (one.getAttribute('aria-label')?.startsWith('Priority of ') === true ? [one.getAttribute('aria-label')] : []))
const isEnvelopes = (request: Request) => new URL(request.url, 'http://mock.local').pathname.endsWith('/envelopes')
const json = (body: unknown, status: number) => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })

/** A node that takes priorities and answers every decision with `status` and `message`, as a team's node that refuses it would. */
function refusing(status: number, message: string) {
  const node = createTestNode({ tickets: true, prioritize: true })
  return { node, client: createApiClient(async (request) => (isEnvelopes(request) ? json({ error: message }, status) : node.handle(request))) }
}

describe('setting a task’s priority from the screen of all the work', () => {
  it('offers a picker only on a task that has a target to set it by, and only when the node takes priorities', async () => {
    renderApp({ path: '/tickets', node: createTestNode({ tickets: true, prioritize: true }), enrolled: true })
    await picker(DATE_TICKET)
    const names = pickers()
    expect(names).toHaveLength(5)
    expect(names).not.toContain('Priority of Explain passkeys on the help page')
  })

  it('offers none when the node does not list the capability', async () => {
    renderApp({ path: '/tickets', node: createTestNode({ tickets: true }), enrolled: true })
    expect(await screen.findByText(DATE_TICKET)).toBeInTheDocument()
    expect(pickers()).toHaveLength(0)
  })

  it('signs the pick for the task’s own target, for the team that reports it, and sends it like a decision', async () => {
    const user = userEvent.setup()
    const node = createTestNode({ tickets: true, prioritize: true })
    renderApp({ path: '/tickets', node, enrolled: true })
    await user.selectOptions(await picker(DATE_TICKET), 'low')
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    expect(node.decisions()).toEqual([{ org: 'acme', team: 'app', answerWith: { kind: 'prioritize', target: 'app#20' }, title: DATE_TICKET, choice: 'low', choiceLabel: 'Low', text: '' }])
    expect(node.envelopes()[0]?.body).toMatchObject({ kind: 'prioritize', org: 'acme', team: 'app', target: 'app#20', payload: { text: '', choice: 'low' } })
    // The ticket says what the node says: nothing is drawn before the node's answer gives it.
    expect(screen.getAllByText('Deferred').length).toBeGreaterThan(0)
  })

  it('clears a priority with `none`', async () => {
    const user = userEvent.setup()
    const node = createTestNode({ tickets: true, prioritize: true })
    renderApp({ path: '/tickets', node, enrolled: true })
    await user.selectOptions(await picker(DATE_TICKET), 'none')
    await waitFor(() => expect(node.envelopes()).toHaveLength(1))
    expect(node.envelopes()[0]?.body.payload).toEqual({ text: '', choice: 'none' })
  })

  it.each([
    [404, 'not found', 'The team’s harness cannot take priorities yet.'],
    [403, 'only the owner of this team sets a priority', 'Only the owner of the team sets a priority.'],
    [400, 'a newer decision for this item was already applied', 'A newer decision for this task was already applied.'],
    [400, 'the team’s node runs release 0.2.0, which does not have a task’s priority being set; it needs an update', 'the team’s node runs release 0.2.0'],
  ])('tells a refusal with %s in the page’s words, or the node’s own when it has none', async (status, message, words) => {
    const user = userEvent.setup()
    const { node, client } = refusing(status, message)
    renderApp({ path: '/tickets', node, client, enrolled: true })
    await user.selectOptions(await picker(DATE_TICKET), 'high')
    const tray = within(await screen.findByRole('region', { name: 'Sending decisions' }))
    expect(await tray.findByText(new RegExp(words.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')))).toBeInTheDocument()
    expect(await tray.findByRole('button', { name: /^Discard/ })).toBeInTheDocument()
    // It says the node refused it, and the same decision sent again would be refused again, so only discarding is offered.
    expect(tray.getByText('The node refused the decision.')).toBeInTheDocument()
    // A priority gives nothing back when it is discarded, so the tray has no discard note at all (the message's own note is pinned in the Composer's tests).
    expect(tray.queryByText(/^Discarding gives/)).toBeNull()
    expect(tray.queryByRole('button', { name: /^Send again/ })).toBeNull()
  })

  it('tells the refusals in Japanese with the glossary’s words', async () => {
    const user = userEvent.setup()
    const { node, client } = refusing(403, 'only the owner of this team sets a priority')
    renderApp({ path: '/tickets', node, client, enrolled: true, locale: 'ja' })
    await user.selectOptions(await screen.findByRole('combobox', { name: `${DATE_TICKET} の優先度` }), 'high')
    expect(await screen.findByText(/優先度を決められるのは、チームの既定の回答者だけです。/)).toBeInTheDocument()
  })

  it('words a priority in the decision log as a priority, never as an answer', async () => {
    const node = createTestNode({ prioritize: true })
    const api = createApiClient((request) => node.handle(request))
    await decideAsTestDevice(api, priorityAnswer({ org: 'acme', team: 'app' }, 'app#20', 'low', DATE_TICKET, 'Low'))
    await decideAsTestDevice(api, priorityAnswer({ org: 'acme', team: 'app' }, 'app#21', 'none', 'Try a dark theme', 'No priority'))
    renderApp({ path: '/desk', node, enrolled: true })
    expect(await screen.findByText('Set the priority of app#20 to Low.')).toBeInTheDocument()
    expect(screen.getByText('Cleared the priority of app#21.')).toBeInTheDocument()
    expect(screen.getByText('Set the priority of app#20 to Low.').closest('li')).not.toHaveTextContent('Chose')
  })

  it('is refused by a node that does not take priorities, as an older node refuses a kind it cannot read', async () => {
    const node = createTestNode()
    const api = createApiClient((request) => node.handle(request))
    await expect(decideAsTestDevice(api, priorityAnswer({ org: 'acme', team: 'app' }, 'app#20', 'low', DATE_TICKET, 'Low'))).rejects.toMatchObject({ status: 400 })
    expect(node.envelopes()).toEqual([])
  })

  it('reads the tasks again when the node has taken the decision, and again when what it kept has been applied', async () => {
    const user = userEvent.setup()
    const node = createTestNode({ tickets: true, prioritize: true })
    let isKept = true
    let ticketReads = 0
    const kept = { id: 'k', org: 'acme', team: 'app', kind: 'prioritize', target: 'app#20', text: '', choice: 'low', decidedAt: '2026-11-24T12:00:00Z', state: { kind: 'queued', attempts: 0, nextAt: '2026-11-24T12:05:00Z' } }
    const client = createApiClient(async (request) => {
      const path = new URL(request.url, 'http://mock.local').pathname
      if (path.endsWith('/tickets')) ticketReads += 1
      if (path === '/api/decisions') return json({ entries: isKept ? [kept] : [] }, 200)
      return node.handle(request)
    })
    renderApp({ path: '/tickets', node, client, enrolled: true })
    await user.selectOptions(await picker(DATE_TICKET), 'low')
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    // The node took it: what it says of the tickets is read again (it was read once, when the page opened).
    await waitFor(() => expect(ticketReads).toBe(2))
    // The node applied it, which ends the queue: read again.
    isKept = false
    await refreshQueries(['decisions'])
    await waitFor(() => expect(ticketReads).toBe(3))
  })

  it('gives the desk no draft back for a priority that is discarded', async () => {
    const user = userEvent.setup()
    const entry = {
      id: 'e'.repeat(32), org: 'acme', team: 'app', itemKey: 'priority:acme:app:app#20', itemTitle: DATE_TICKET, text: '', draft: { text: '', choice: 'low' },
      envelope: { body: { id: 'e'.repeat(32), kind: 'prioritize' }, signer: 'd-000000000000', signature: 'x' }, createdAt: '2026-11-24T12:00:00Z', attempts: 1, phase: 'failed', reason: 'refused',
    }
    window.localStorage.setItem(OUTBOX_STORAGE_KEY, JSON.stringify([entry]))
    renderApp({ path: '/desk', node: createTestNode({ prioritize: true }), enrolled: true })
    await user.click(await screen.findByRole('button', { name: /^Discard/ }))
    await waitFor(() => expect(screen.queryByRole('button', { name: /^Discard/ })).not.toBeInTheDocument())
    expect(window.sessionStorage.getItem('agency.drafts') ?? '').not.toContain('priority:')
  })

  describe('a decision queued at the node, when a task and a pending decision share a name', () => {
    const PENDING = 'Drop support for the old export format?'
    const queued = (kind: string) => ({ id: 'q', org: 'acme', team: 'app', kind, target: 'app#14', text: '', choice: 'low', decidedAt: '2026-11-24T12:00:00Z', state: { kind: 'queued', attempts: 0, nextAt: '2026-11-24T12:05:00Z' } })
    const deskWithQueued = (kind: string) => {
      const node = createTestNode({ prioritize: true })
      const client = createApiClient(async (request) => (new URL(request.url, 'http://mock.local').pathname === '/api/decisions' ? json({ entries: [queued(kind)] }, 200) : node.handle(request)))
      renderApp({ path: '/desk', node, client, enrolled: true })
    }

    it('leaves the pending decision on the desk while a priority for the same name is queued: a priority answers no request', async () => {
      deskWithQueued('prioritize')
      expect(await screen.findByRole('option', { name: new RegExp(PENDING) })).toBeInTheDocument()
      await screen.findByText(/Recent decisions/)
      expect(screen.getByRole('option', { name: new RegExp(PENDING) })).toBeInTheDocument()
    })

    it('takes it off the desk while a judgment of it is queued (the same log, the same name)', async () => {
      deskWithQueued('judge')
      await screen.findByText(/Recent decisions/)
      await waitFor(() => expect(screen.queryByRole('option', { name: new RegExp(PENDING) })).not.toBeInTheDocument())
    })
  })
})
