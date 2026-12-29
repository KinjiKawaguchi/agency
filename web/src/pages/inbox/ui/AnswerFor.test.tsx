import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { handled, openDecide, showOthers } from '@/test/inboxMenus'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { teamOf, withRequestFor, PROPOSAL_OPEN } from '@/test/views'
import { toTeam } from '@/api/teams'
import { openItems } from '@/entities/request'
import { warmInbox } from '@/test/warmPages'
import { filterTree } from './list/narrow/menus'

beforeAll(() => Promise.all([warmInbox(), filterTree.load()]))

const REQUEST = 'r-20261124-120000-e5f6'
const TITLE = 'Should the nightly export include archived projects?'
const nodeFor = (label: string) => createTestNode({ view: withRequestFor('finance'), relayedFor: { [REQUEST]: { id: 'finance', label } } })
const groupOf = (name: RegExp): HTMLElement => screen.getByRole('heading', { level: 2, name }).parentElement as HTMLElement
const pileRow = async () => (await screen.findAllByText(TITLE)).map((one) => one.closest('button')).find((one) => one !== null) as HTMLElement

describe('a request addressed to a seat or an external party the viewer answers for', () => {
  it('says whom it is for, on the pile and on the paper, in the words of the glossary', async () => {
    renderApp({ node: nodeFor('Erin (outside counsel)'), path: `/desk?item=acme:app:${REQUEST}`, enrolled: true })
    const row = within(await pileRow())
    expect(row.getByText('Answer for Erin (outside counsel)')).toBeInTheDocument()
    const heading = await screen.findByRole('heading', { level: 2, name: TITLE })
    const head = within(heading.closest('header') as HTMLElement)
    expect(head.getByText('You answer for Erin (outside counsel)')).toBeInTheDocument()
    expect(head.getByRole('button', { name: 'About answering for someone' })).toBeInTheDocument()
    expect(head.getByText('Erin (outside counsel) does not answer in Agency, so this came to you, who answers for them.')).toBeInTheDocument()
    expect(screen.getAllByText(/^Answer for /)).toHaveLength(1)
  })

  it('says it in Japanese in the short words of a row, 代理', async () => {
    renderApp({ node: nodeFor('Erin'), path: '/desk', enrolled: true, locale: 'ja' })
    expect(within(await pileRow()).getByText('Erinの代理')).toBeInTheDocument()
  })

  it('shows the label as text: a label with markup is not markup', async () => {
    renderApp({ node: nodeFor('<b>Erin</b>'), path: '/desk', enrolled: true })
    expect(within(await pileRow()).getByText('Answer for <b>Erin</b>')).toBeInTheDocument()
    expect(document.querySelector('.pile-for b, .inbox-stand-in b')).toBeNull()
  })

  it('says nothing of it for a request that is the viewer’s own', async () => {
    renderApp({ node: nodeFor('Erin'), path: '/desk', enrolled: true })
    await pileRow()
    expect(screen.queryAllByText(/^Answer for /)).toHaveLength(1)
    const own = (await screen.findAllByText('Add a second frontend agent')).map((one) => one.closest('button')).find((one) => one !== null) as HTMLElement
    expect(within(own).queryByText(/^Answer for /)).not.toBeInTheDocument()
  })

  it('sends nothing of whom it answers for, and the log, which the node writes, says it answered for them', async () => {
    const user = userEvent.setup()
    const node = nodeFor('Erin (outside counsel)')
    renderApp({ node, path: `/desk?item=acme:app:${REQUEST}`, enrolled: true })
    await user.click((await openDecide()).getByRole('checkbox', { name: /Include them/ }))
    await user.click(screen.getByRole('button', { name: /Include them/ }))
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    // A client cannot say whom it answered for: nothing of it is in what was sent, and the node says it in the log.
    expect(node.decisions()[0]).not.toHaveProperty('relayedFor')
    const log = await createApiClient((request) => node.handle(request)).decisions(10)
    expect(log.entries[0]).toMatchObject({ target: REQUEST, relayedFor: { id: 'finance', label: 'Erin (outside counsel)' } })
    expect(await within(await handled()).findByText('Answered for Erin (outside counsel).')).toBeInTheDocument()
  })

  it('says nothing in the log for a label with nothing in it', async () => {
    const user = userEvent.setup()
    const node = nodeFor('  ')
    renderApp({ node, path: `/desk?item=acme:app:${REQUEST}`, enrolled: true })
    await user.click((await openDecide()).getByRole('checkbox', { name: /Include them/ }))
    await user.click(screen.getByRole('button', { name: /Include them/ }))
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    expect((await createApiClient((request) => node.handle(request)).decisions(10)).entries[0]).toMatchObject({ relayedFor: { label: '  ' } })
    await handled()
    expect(screen.queryByText(/^Answered for /)).not.toBeInTheDocument()
    expect(screen.queryAllByText(/^Answer for /)).toHaveLength(0)
  })

  it('has no one in the log for a decision that is the viewer’s own', async () => {
    const user = userEvent.setup()
    const node = nodeFor('Erin')
    renderApp({ node, path: PROPOSAL_OPEN, enrolled: true })
    await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
    await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    const log = await createApiClient((request) => node.handle(request)).decisions(10)
    expect(log.entries[0]).not.toHaveProperty('relayedFor')
    await handled()
    expect(screen.queryByText(/^Answered for /)).not.toBeInTheDocument()
  })
})

/**
 * What a team on another node answers when it does not address the reader by a name there, and the reader answers only for a seat
 * (docs/protocol.md, "Requests"): no `viewer`, and in `mine` only the requests of that seat, each with whom it is for.
 */
function throughSeatOnly(node: ReturnType<typeof createTestNode>) {
  return createApiClient(async (request) => {
    const reply = await node.handle(request)
    if (!new URL(request.url, 'http://mock.local').pathname.endsWith('/teams/app/view')) return reply
    const { viewer: _viewer, ...snapshot } = (await reply.json()) as { viewer?: string; mine: string[] }
    return new Response(JSON.stringify({ ...snapshot, mine: [REQUEST] }), { headers: { 'content-type': 'application/json' } })
  })
}

describe('a team on another node that does not address the viewer by a name, only through a seat', () => {
  it('shows the request of the seat, whom it is for, as the viewer’s only, and the others as waiting on someone else', async () => {
    const node = nodeFor('Erin (outside counsel)')
    renderApp({ node, client: throughSeatOnly(node), path: `/desk?item=acme:app:${REQUEST}`, enrolled: true })
    expect(within(await pileRow()).getByText('Answer for Erin (outside counsel)')).toBeInTheDocument()
    const heading = await screen.findByRole('heading', { level: 2, name: TITLE })
    expect(within(heading.closest("header") as HTMLElement).getByText("You answer for Erin (outside counsel)")).toBeInTheDocument()
    // The seat's request is the only one in the list of what waits for the viewer; every other request waits on someone else, with no "Answer for" line.
    const mine = screen.getByRole('listbox', { name: 'Inbox' })
    expect(within(mine).getAllByRole('option')).toHaveLength(1)
    expect(within(mine).getByText(TITLE)).toBeInTheDocument()
    await showOthers()
    const others = groupOf(/^Waiting for another member’s reply/)
    expect(within(others).getByText('Add a second frontend agent')).toBeInTheDocument()
    expect(within(others).queryByText(TITLE)).not.toBeInTheDocument()
    expect(within(others).queryByText(/^Answer for /)).not.toBeInTheDocument()
  })

  it('is answered for the seat: nothing of it is sent, and the log, which the node writes, says whom it was for', async () => {
    const user = userEvent.setup()
    const node = nodeFor('Erin (outside counsel)')
    renderApp({ node, client: throughSeatOnly(node), path: `/desk?item=acme:app:${REQUEST}`, enrolled: true })
    await user.click((await openDecide()).getByRole('checkbox', { name: /Include them/ }))
    await user.click(screen.getByRole('button', { name: /Include them/ }))
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    expect(node.decisions()[0]).not.toHaveProperty('relayedFor')
    expect(await within(await handled()).findByText('Answered for Erin (outside counsel).')).toBeInTheDocument()
  })

  it('says a party the definition does not have yet by its id, which the node gives in place of a label', async () => {
    const node = createTestNode({ view: withRequestFor('finance'), relayedFor: { [REQUEST]: { id: 'finance', label: 'finance' } } })
    renderApp({ node, client: throughSeatOnly(node), path: `/desk?item=acme:app:${REQUEST}`, enrolled: true })
    expect(within(await pileRow()).getByText('Answer for finance')).toBeInTheDocument()
  })
})

describe('how the snapshot says whom a request is for', () => {
  it('says nothing for a label with nothing in it', () => {
    const base = { view: withRequestFor('finance'), viewer: 'owner', mine: [REQUEST], waitingOnViewer: [], source: { kind: 'local' as const } }
    for (const label of ['', '   ']) expect(openItems([toTeam({ ...base, relayedFor: { [REQUEST]: label } })]).find((one) => one.request.id === REQUEST)?.relayedFor, JSON.stringify(label)).toBeUndefined()
  })

  it('is kept as the label for each request id, and is nothing when the node leaves it out', () => {
    const base = { view: withRequestFor('finance'), viewer: 'owner', mine: [REQUEST], waitingOnViewer: [], source: { kind: 'local' as const } }
    const [item] = openItems([toTeam({ ...base, relayedFor: { [REQUEST]: 'Erin' } })]).filter((one) => one.request.id === REQUEST)
    expect(item?.relayedFor).toBe('Erin')
    const [bare] = openItems([toTeam(base)]).filter((one) => one.request.id === REQUEST)
    expect(bare?.relayedFor).toBeUndefined()
    expect(openItems([teamOf(withRequestFor('finance'), 'owner', [REQUEST], { [REQUEST]: 'Erin' })]).find((one) => one.request.id === REQUEST)?.relayedFor).toBe('Erin')
  })
})
