import { cleanup, screen, waitFor, within } from '@testing-library/react'
import { createApiClient } from '../api/client'
import { buildEnvelope } from '../device/envelope'
import { newEnvelopeId } from '../device/envelope'
import { signEnvelope } from '../device/envelope'
import type { KeptDecision } from '../outbox/entry'
import { ticketKey } from '../outbox/entry'
import { OUTBOX_STORAGE_KEY, loadOutbox, saveOutbox } from '../outbox/storage'
import { renderApp } from '../test/render'
import { createTestNode, decideAsTestDevice, TEST_DEVICE, TEST_DEVICE_ID } from '../test/testDevice'
import { createTicketAnswer } from './createTicket'

const scope = { org: 'acme', team: 'app' }
const isEnvelopes = (request: Request) => new URL(request.url, 'http://mock.local').pathname.endsWith('/envelopes')
const json = (body: unknown, status: number) => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })

/** A new task as this browser keeps it until the node has taken it: signed by the test device, as the hook keeps one. */
async function keptTicket(title: string): Promise<KeptDecision> {
  const answer = createTicketAnswer(scope, 'app#10', title, 'high', 'High')
  const envelope = await signEnvelope(TEST_DEVICE, TEST_DEVICE_ID, buildEnvelope({ answer, account: 'alice', id: newEnvelopeId(), at: new Date() }))
  const id = envelope.body.id
  return { kind: 'ticket', id, org: 'acme', team: 'app', itemKey: ticketKey('acme', 'app', id), itemTitle: title, chosenLabel: 'High', text: title, draft: { text: title, choice: 'high' }, envelope, title, choiceLabel: 'High', createdAt: new Date().toISOString(), attempts: 0, phase: 'sending' }
}

describe('a new ticket as a decision', () => {
  it('is taken by a node that lists the capability, as the envelope kind createTicket with the title as its text and the priority as its choice', async () => {
    const node = createTestNode({ createTicket: true })
    const api = createApiClient((request) => node.handle(request))
    await decideAsTestDevice(api, createTicketAnswer(scope, 'app#10', 'Fix the sign-in link', 'high', 'High'))
    expect(node.envelopes()[0]?.body).toMatchObject({ kind: 'createTicket', org: 'acme', team: 'app', target: 'app#10', payload: { text: 'Fix the sign-in link', choice: 'high' } })
  })

  it('is refused by a node that does not list it, as an older node refuses a kind it cannot read', async () => {
    const node = createTestNode()
    const api = createApiClient((request) => node.handle(request))
    await expect(decideAsTestDevice(api, createTicketAnswer(scope, 'app#10', 'Fix it', undefined, undefined))).rejects.toMatchObject({ status: 400 })
    expect(node.envelopes()).toEqual([])
  })

  it('is told in the decision log as a new ticket with its title, never as an answer', async () => {
    const node = createTestNode({ createTicket: true })
    const api = createApiClient((request) => node.handle(request))
    await decideAsTestDevice(api, createTicketAnswer(scope, 'app#10', 'Fix the sign-in link', 'high', 'High'))
    await decideAsTestDevice(api, createTicketAnswer(scope, 'app', 'Write the changelog', undefined, undefined))
    renderApp({ path: '/desk', node, enrolled: true })
    expect(await screen.findByText('Fix the sign-in link')).toBeInTheDocument()
    expect(screen.getByText('A new task, priority High.')).toBeInTheDocument()
    expect(screen.getByText('A new task.')).toBeInTheDocument()
    expect(screen.getByText('A new task, priority High.').closest('li')).not.toHaveTextContent('Chose')
  })

  it('is told in Japanese with the glossary’s words', async () => {
    const node = createTestNode({ createTicket: true })
    const api = createApiClient((request) => node.handle(request))
    await decideAsTestDevice(api, createTicketAnswer(scope, 'app#10', 'リンクを直す', 'high', '高'))
    renderApp({ path: '/desk', node, enrolled: true, locale: 'ja' })
    expect(await screen.findByText('新しいタスク、優先度「高」。')).toBeInTheDocument()
  })
})

describe('a new ticket kept in the browser', () => {
  it('is not told in the tray while it is on its way, and is when it is being tried again', async () => {
    const node = createTestNode({ createTicket: true })
    const hold = createApiClient(async (request) => (isEnvelopes(request) ? new Promise<Response>(() => undefined) : node.handle(request)))
    saveOutbox([await keptTicket('Fix the sign-in link')])
    renderApp({ path: '/desk', node, client: hold, enrolled: true })
    await new Promise((resolve) => setTimeout(resolve, 300))
    expect(screen.queryByRole('region', { name: 'Sending decisions' })).not.toBeInTheDocument()
    const down = createApiClient(async (request) => (isEnvelopes(request) ? json({ error: 'The node is busy.' }, 503) : node.handle(request)))
    cleanup()
    renderApp({ path: '/desk', node, client: down, enrolled: true })
    const tray = within(await screen.findByRole('region', { name: 'Sending decisions' }))
    expect(await tray.findByText(/Not sent yet/)).toBeInTheDocument()
  })

  it('is sent to the node, and leaves the tray once the node has taken it', async () => {
    const node = createTestNode({ createTicket: true })
    saveOutbox([await keptTicket('Fix the sign-in link')])
    renderApp({ path: '/desk', node, enrolled: true })
    await waitFor(() => expect(node.envelopes()).toHaveLength(1))
    expect(node.envelopes()[0]?.body).toMatchObject({ kind: 'createTicket', payload: { text: 'Fix the sign-in link', choice: 'high' } })
    await waitFor(() => expect(loadOutbox()).toHaveLength(0))
  })

  it.each([
    [404, 'not found', 'This team’s board does not take tasks from here.'],
    [403, 'only the owner of this team creates a ticket', 'Only this team’s owner can make a task here.'],
    [400, 'malformed title', 'The node did not accept it: “malformed title”'],
  ])('tells a refusal with %s in the page’s words, or the node’s own, and offers only to discard it', async (status, message, words) => {
    const node = createTestNode({ createTicket: true })
    const client = createApiClient(async (request) => (isEnvelopes(request) ? json({ error: message }, status) : node.handle(request)))
    saveOutbox([await keptTicket('Fix the sign-in link')])
    renderApp({ path: '/desk', node, client, enrolled: true })
    const tray = within(await screen.findByRole('region', { name: 'Sending decisions' }))
    expect(await tray.findByText(words)).toBeInTheDocument()
    expect(tray.getByText('Fix the sign-in link')).toBeInTheDocument()
    expect(await tray.findByRole('button', { name: /^Discard/ })).toBeInTheDocument()
    expect(tray.queryByRole('button', { name: /^Send again/ })).toBeNull()
    // A new task gives nothing back when it is discarded, so the tray has no discard note at all.
    expect(tray.queryByText(/^Discarding gives/)).toBeNull()
  })

  it('tells the refusals in Japanese with AgencyWeb2’s sentences', async () => {
    const node = createTestNode({ createTicket: true })
    const client = createApiClient(async (request) => (isEnvelopes(request) ? json({ error: 'forbidden' }, 403) : node.handle(request)))
    saveOutbox([await keptTicket('リンクを直す')])
    renderApp({ path: '/desk', node, client, enrolled: true, locale: 'ja' })
    expect(await screen.findByText('このタスクを作れるのは、このチームの既定の回答者だけです。')).toBeInTheDocument()
  })

  it('is read back from the browser as a new ticket, beside what else is kept', async () => {
    saveOutbox([await keptTicket('Fix the sign-in link')])
    expect(loadOutbox().map((one) => [one.kind, one.itemTitle])).toEqual([['ticket', 'Fix the sign-in link']])
    expect(window.localStorage.getItem(OUTBOX_STORAGE_KEY)).toContain('"kind":"ticket"')
  })
})
