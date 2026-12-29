import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import sampleMembers from '../../../../../../testdata/client/org-members.json' with { type: 'json' }
import { createApiClient } from '@/api/client'
import { phoneWidth } from '@/test/phoneWidth'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'

/** The page's row under the organization in the main menu. */
const membersRow = () => screen.queryByRole('link', { name: 'Members' })
/** The chart is there for everyone, and is what opens for who does not have the page. */
const otherRow = () => waitFor(() => expect(screen.getByRole('link', { name: 'Org chart' })).toHaveAttribute('aria-current', 'page'))
/** The one list of the people. */
const people = async () => within(await screen.findByRole('list', { name: 'People' }))
/** The row of the one the list names so: whatever is folded in it is there too. */
const rowOf = async (label: string) => within((await people()).getByText(label).closest('li') as HTMLElement)
/** Those the list shows now, by name. */
const shown = async () => (await people()).queryAllByRole('listitem').map((row) => row.querySelector('b')?.textContent).filter((name) => name !== undefined)
const pressFilter = (name: string) => userEvent.click(within(screen.getByRole('group', { name: 'Standing' })).getByRole('button', { name }))
/** A node whose members answer is `answer`, whatever the sample says. */
const answering = (answer: unknown, options: Parameters<typeof createTestNode>[0] = {}) => {
  const node = createTestNode({ members: true, ...options })
  return { node, client: createApiClient(async (request) => (new URL(request.url, 'http://mock.local').pathname.endsWith('/members') ? new Response(JSON.stringify(answer), { headers: { 'content-type': 'application/json' } }) : node.handle(request))) }
}
const refused = (status: number) => (): Promise<Response> => Promise.resolve(new Response(JSON.stringify({ error: 'no' }), { status, headers: { 'content-type': 'application/json' } }))

describe('the owner’s members, on a page of the organization', () => {
  it('draws everyone the node gives in one list, each with how they stand in the org, and what waits for the root key', async () => {
    renderApp({ path: '/org?page=members', node: createTestNode({ members: true }), enrolled: true })
    expect(await shown()).toEqual(['ALICE', 'BOB', 'Carol', 'Dan (finance)', 'Erin (outside counsel)'])
    // Alice's three devices, with the kind of key each holds (a browser's key is Ed25519, an app's P-256).
    const alice = await rowOf('ALICE')
    expect(alice.getByText(/^Laptop, browser or CLI key, added /)).toBeInTheDocument()
    expect(alice.getByText(/^iPad, phone or app key, added /)).toBeInTheDocument()
    expect((await rowOf('BOB')).getByText('No browser or app yet.')).toBeInTheDocument()
    const seat = await rowOf('Dan (finance)')
    expect(seat.getByText('Not joined')).toBeInTheDocument()
    expect(seat.getByText('Ask about: invoices')).toBeInTheDocument()
    const outside = await rowOf('Erin (outside counsel)')
    expect(outside.getByText('Outside')).toBeInTheDocument()
    expect(outside.getByText('Answered by ALICE')).toBeInTheDocument()
    expect(screen.getByRole('heading', { name: 'Waiting for the root key' })).toBeInTheDocument()
    expect(screen.getByText(/^Remove device d-2ad2694ace04 of carol, received /)).toBeInTheDocument()
  })

  it('opens and folds a member in their place', async () => {
    renderApp({ path: '/org?page=members', node: createTestNode({ members: true }), enrolled: true })
    const row = (await people()).getByRole('button', { name: /^ALICE/ })
    expect(row).toHaveAttribute('aria-expanded', 'false')
    expect((await rowOf('ALICE')).queryByRole('list')).not.toBeInTheDocument()
    await userEvent.click(row)
    expect(row).toHaveAttribute('aria-expanded', 'true')
    expect((await rowOf('ALICE')).getByRole('list')).toBeInTheDocument()
  })

  it('narrows the list by standing, where whoever has no address yet has joined too', async () => {
    const answer = { ...sampleMembers, members: sampleMembers.members.map((member) => (member.id === 'carol' ? { ...member, hasSignIn: false } : member)) }
    const { node, client } = answering(answer)
    renderApp({ path: '/org?page=members', node, client, enrolled: true })
    await people()
    for (const [name, found] of [['Joined', ['ALICE', 'BOB', 'Carol']], ['Email not set', ['Carol']], ['Not joined', ['Dan (finance)']], ['Outside', ['Erin (outside counsel)']]] as const) {
      await pressFilter(name)
      expect(await shown()).toEqual(found)
    }
    await pressFilter('All')
    expect(await shown()).toHaveLength(5)
  })

  it('looks for a name, together with the filter, and says so when no one fits', async () => {
    renderApp({ path: '/org?page=members', node: createTestNode({ members: true }), enrolled: true })
    await people()
    await userEvent.type(screen.getByRole('searchbox', { name: 'Search: Name or unit' }), 'dan')
    expect(await shown()).toEqual(['Dan (finance)'])
    expect(screen.queryByText('Nothing found.')).not.toBeInTheDocument()
    await pressFilter('Joined')
    expect(screen.getByText('Nothing found.')).toBeInTheDocument()
  })

  it('lists the agents of the chart with their units a press away, asks for the chart only then, and says nothing of what they are doing', async () => {
    const node = createTestNode({ members: true, chart: 'sample' })
    const asked: string[] = []
    const client = createApiClient((request) => {
      asked.push(new URL(request.url, 'http://mock.local').pathname)
      return node.handle(request)
    })
    renderApp({ path: '/org?page=members', node, client, enrolled: true })
    await people()
    expect(asked.some((path) => path.endsWith('/chart'))).toBe(false)
    await userEvent.click(screen.getByRole('button', { name: 'Agents' }))
    const agents = within(await screen.findByRole('list', { name: 'Agents' }))
    expect(agents.getAllByRole('listitem').map((row) => [...row.querySelectorAll('b, .mb-place')].map((part) => part.textContent))).toEqual([['Development lead', 'Development'], ['App lead', 'App']])
    expect(screen.queryByRole('list', { name: 'People' })).not.toBeInTheDocument()
    expect(screen.queryByRole('group', { name: 'Standing' })).not.toBeInTheDocument()
  })

  it('says why the agents cannot be listed when the chart cannot be read', async () => {
    const node = createTestNode({ members: true })
    const client = createApiClient((request) => (new URL(request.url, 'http://mock.local').pathname.endsWith('/chart') ? refused(500)() : node.handle(request)))
    renderApp({ path: '/org?page=members', node, client, enrolled: true })
    await people()
    await userEvent.click(screen.getByRole('button', { name: 'Agents' }))
    expect(await screen.findByRole('alert')).toBeInTheDocument()
    expect(screen.queryByText('This org has no agents.')).not.toBeInTheDocument()
  })

  it('says a hosted member is hosted by this node, with whether a sign-in is set, and never an address', async () => {
    const { container } = renderApp({ path: '/org?page=members', node: createTestNode({ members: true }), enrolled: true })
    const carol = await rowOf('Carol')
    expect(carol.getByText('Hosted by this node')).toBeInTheDocument()
    expect(carol.getByText('A sign-in is set')).toBeInTheDocument()
    expect(container.textContent).not.toMatch(/@/)
  })

  it('is a page under the organization in the menu for the owner, and the one that is open', async () => {
    renderApp({ path: '/org?page=members', node: createTestNode({ members: true }), enrolled: true })
    await people()
    expect(membersRow()).toHaveAttribute('aria-current', 'page')
    expect(screen.getByRole('heading', { level: 2, name: 'Members' })).toBeInTheDocument()
  })

  it('does not ask a node that does not list the capability, says it does not report members, and has no row in the menu', async () => {
    const node = createTestNode()
    const asked: string[] = []
    const client = createApiClient((request) => {
      asked.push(new URL(request.url, 'http://mock.local').pathname)
      return node.handle(request)
    })
    renderApp({ path: '/org?page=members', node, client, enrolled: true })
    await otherRow()
    expect(asked.some((path) => path.endsWith('/members'))).toBe(false)
    expect(membersRow()).not.toBeInTheDocument()
  })

  it('shows nothing, says nothing and has no row in the menu for anyone the node answers 403 (not the owner)', async () => {
    const node = createTestNode({ members: true })
    const client = createApiClient((request) => (new URL(request.url, 'http://mock.local').pathname.endsWith('/members') ? refused(403)() : node.handle(request)))
    renderApp({ path: '/org?page=members', node, client, enrolled: true })
    await otherRow()
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
    expect(membersRow()).not.toBeInTheDocument()
  })

  it('is not taken from the owner by a failure: the row stays and says so in place', async () => {
    const node = createTestNode({ members: true })
    const client = createApiClient((request) => (new URL(request.url, 'http://mock.local').pathname.endsWith('/members') ? refused(500)() : node.handle(request)))
    renderApp({ path: '/org?page=members', node, client, enrolled: true })
    expect(await screen.findByRole('alert')).toBeInTheDocument()
    expect(membersRow()).toBeInTheDocument()
  })

  it('reads again what failed on a click of the notice, and then draws the list', async () => {
    const node = createTestNode({ members: true })
    let isDown = true
    const client = createApiClient((request) => (isDown && new URL(request.url, 'http://mock.local').pathname.endsWith('/members') ? refused(500)() : node.handle(request)))
    const user = userEvent.setup()
    renderApp({ path: '/org?page=members', node, client, enrolled: true })
    await screen.findByRole('alert')
    isDown = false
    await user.click(screen.getByRole('button', { name: 'Read again' }))
    expect(await screen.findByText('ALICE')).toBeInTheDocument()
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
  })

  it('says an org with nothing in it so, never a count made up', async () => {
    const node = createTestNode({ members: true })
    const client = createApiClient(async (request) => {
      if (!new URL(request.url, 'http://mock.local').pathname.endsWith('/members')) return node.handle(request)
      return new Response(JSON.stringify({ org: 'acme', members: [], seats: [], externals: [] }), { headers: { 'content-type': 'application/json' } })
    })
    renderApp({ path: '/org?page=members', node, client, enrolled: true })
    expect(await screen.findByText('This org has no members.')).toBeInTheDocument()
    expect(screen.queryByRole('heading', { name: 'Waiting for the root key' })).not.toBeInTheDocument()
  })

  it('refuses an answer with a role it cannot say, in place, and draws no one', async () => {
    const node = createTestNode({ members: true })
    const client = createApiClient(async (request) => {
      if (!new URL(request.url, 'http://mock.local').pathname.endsWith('/members')) return node.handle(request)
      return new Response(JSON.stringify({ org: 'acme', members: [{ id: 'x', label: 'X', role: 'boss', isHosted: false, devices: [] }], seats: [], externals: [] }), { headers: { 'content-type': 'application/json' } })
    })
    renderApp({ path: '/org?page=members', node, client, enrolled: true })
    expect(await screen.findByRole('alert')).toBeInTheDocument()
    expect(screen.queryByText('X')).not.toBeInTheDocument()
  })

  it('says a hosted member whose sign-in is not set yet, apart from one whose is', async () => {
    const { node, client } = answering({ org: 'acme', members: [{ id: 'carol', label: 'Carol', role: 'member', isHosted: true, hasSignIn: false, devices: [] }], seats: [], externals: [] })
    renderApp({ path: '/org?page=members', node, client, enrolled: true })
    const carol = await rowOf('Carol')
    expect(carol.getByText('No sign-in is set yet')).toBeInTheDocument()
    expect(carol.getByText('Email not set')).toBeInTheDocument()
    expect(screen.queryByText(/A sign-in is set/)).not.toBeInTheDocument()
  })

  it('says who answers for a seat by name, and that the team’s owner answers when it names no one', async () => {
    const { node, client } = answering({
      org: 'acme',
      members: [{ id: 'bob', label: 'BOB', role: 'member', isHosted: false, devices: [] }],
      seats: [{ id: 'dan', label: 'Dan (finance)', askAbout: ['invoices'], answeredBy: ['bob'] }, { id: 'eve', label: 'Eve (legal)', askAbout: [], answeredBy: [] }],
      externals: [],
    })
    renderApp({ path: '/org?page=members', node, client, enrolled: true })
    expect((await rowOf('Dan (finance)')).getByText('Answered by BOB')).toBeInTheDocument()
    const eve = await rowOf('Eve (legal)')
    expect(eve.getByText('The team’s owner answers.')).toBeInTheDocument()
    expect(eve.getByText('Nothing to ask about is stated.')).toBeInTheDocument()
  })

  it('says of a seat placed in a unit the unit’s name alone, no place where the chart lacks the unit, and the department of a seat in none', async () => {
    const seat = (id: string, unit?: string) => ({ id, label: id, department: 'ops', ...(unit === undefined ? {} : { unit }), askAbout: [], answeredBy: [] })
    const { node, client } = answering({ org: 'acme', members: [], seats: [seat('dan', 'dev'), seat('eve', 'gone'), seat('fay')], externals: [] }, { chart: 'sample' })
    renderApp({ path: '/org?page=members', node, client, enrolled: true })
    const seats = await people()
    const placeOf = (label: string) => within(seats.getByText(label).closest('li') as HTMLElement)
    expect(await placeOf('dan').findByText('Development')).toBeInTheDocument()
    expect(placeOf('dan').queryByText('Department ops')).toBeNull()
    expect(placeOf('eve').queryByText('Department ops')).toBeNull()
    expect(document.querySelector('[aria-busy="true"]')).toBeNull()
    expect(placeOf('fay').getByText('Department ops')).toBeInTheDocument()
  })

  it('holds the place of a seat in a unit while the chart that names it is read', async () => {
    const answer = { org: 'acme', members: [], seats: [{ id: 'dan', label: 'dan', department: 'ops', unit: 'dev', askAbout: [], answeredBy: [] }], externals: [] }
    const node = createTestNode({ members: true })
    const client = createApiClient(async (request) => {
      const { pathname } = new URL(request.url, 'http://mock.local')
      if (pathname.endsWith('/chart')) return new Promise<Response>(() => undefined)
      return pathname.endsWith('/members') ? new Response(JSON.stringify(answer), { headers: { 'content-type': 'application/json' } }) : node.handle(request)
    })
    renderApp({ path: '/org?page=members', node, client, enrolled: true })
    const row = (await (await people()).findByText('dan')).closest('li') as HTMLElement
    expect(row.querySelector('[aria-busy="true"]')).not.toBeNull()
    expect(within(row).queryByText('Department ops')).toBeNull()
  })

  it('says why a seat’s unit cannot be named when the chart cannot be read, and names no place for it', async () => {
    const answer = { org: 'acme', members: [], seats: [{ id: 'dan', label: 'dan', department: 'ops', unit: 'dev', askAbout: [], answeredBy: [] }], externals: [] }
    const node = createTestNode({ members: true })
    const client = createApiClient(async (request) => {
      const { pathname } = new URL(request.url, 'http://mock.local')
      if (pathname.endsWith('/chart')) return refused(500)()
      return pathname.endsWith('/members') ? new Response(JSON.stringify(answer), { headers: { 'content-type': 'application/json' } }) : node.handle(request)
    })
    renderApp({ path: '/org?page=members', node, client, enrolled: true })
    const seats = await people()
    expect(await screen.findByRole('alert')).toHaveTextContent('the units')
    expect(seats.queryByText('Department ops')).toBeNull()
    expect(seats.getByText('dan').closest('li')?.querySelector('[aria-busy="true"]')).toBeNull()
  })

  it('draws what to ask about without a character that reorders the line', async () => {
    const { node, client } = answering({ org: 'acme', members: [], seats: [{ id: 'dan', label: 'Dan', askAbout: [`in${String.fromCodePoint(0x202e)}voices`], answeredBy: [] }], externals: [] })
    const { container } = renderApp({ path: '/org?page=members', node, client, enrolled: true })
    expect(await screen.findByText('Ask about: in?voices')).toBeInTheDocument()
    expect(container.textContent).not.toContain(String.fromCodePoint(0x202e))
  })

  it('refuses an answer with a key kind it cannot say, in place', async () => {
    const { node, client } = answering({ org: 'acme', members: [{ id: 'x', label: 'X', role: 'member', isHosted: false, devices: [{ id: 'd-1', label: 'Old', keyKind: 'rsa', addedAt: '2026-11-24T12:00:00Z' }] }], seats: [], externals: [] })
    renderApp({ path: '/org?page=members', node, client, enrolled: true })
    expect(await screen.findByRole('alert')).toBeInTheDocument()
    expect(screen.queryByText('X')).not.toBeInTheDocument()
  })

  it('says a failure to read what the node says of itself in place, and does not call it a node without members', async () => {
    const node = createTestNode({ members: true })
    const client = createApiClient((request) => (new URL(request.url, 'http://mock.local').pathname === '/api/about' ? refused(500)() : node.handle(request)))
    renderApp({ path: '/org?page=members', node, client, enrolled: true })
    expect(await screen.findByRole('alert')).toBeInTheDocument()
    expect(screen.queryByText('This node does not report members yet.')).not.toBeInTheDocument()
  })

  it('asks the node nothing of what it says of itself or of members for a hosted member, who has no such row', async () => {
    const node = createTestNode({ members: true, guest: { member: 'dave', label: 'Dave' } })
    const asked: string[] = []
    const client = createApiClient((request) => {
      asked.push(new URL(request.url, 'http://mock.local').pathname)
      return node.handle(request)
    })
    // A phone's width, where the list is the whole screen: beside the list the devices would be open, which ask what
    // the node says of itself to rename a device, as a guest may (docs/protocol.md).
    const restore = phoneWidth()
    try {
      renderApp({ path: '/settings', node, client, enrolled: true })
      await screen.findByRole('button', { name: /^Browsers and apps/ })
      expect(membersRow()).not.toBeInTheDocument()
      expect(asked.some((path) => path.endsWith('/members'))).toBe(false)
      expect(asked).not.toContain('/api/about')
    } finally {
      restore()
    }
  })

  it('reads no members for a hosted member, even once the node has said what it takes', async () => {
    const node = createTestNode({ members: true, deviceRename: true, guest: { member: 'dave', label: 'Dave' } })
    const asked: string[] = []
    const client = createApiClient((request) => {
      asked.push(new URL(request.url, 'http://mock.local').pathname)
      return node.handle(request)
    })
    renderApp({ path: '/org?page=members', node, client, enrolled: true })
    // The address leads a hosted member to their decisions; the devices they open next read what the node says of itself, to rename one: that answer is then in the cache the rows' access reads.
    await userEvent.click(await screen.findByRole('link', { name: 'Settings' }))
    await userEvent.click(await screen.findByRole('link', { name: 'Browsers and apps that sign' }))
    expect((await screen.findAllByRole('button', { name: /^Rename / })).length).toBeGreaterThan(0)
    expect(membersRow()).not.toBeInTheDocument()
    expect(asked.some((path) => path.endsWith('/members'))).toBe(false)
  })

  it('says it in Japanese', async () => {
    renderApp({ path: '/org?page=members', node: createTestNode({ members: true }), enrolled: true, locale: 'ja' })
    expect(await screen.findByRole('link', { name: 'メンバー' })).toBeInTheDocument()
    expect(await screen.findByText('組織の鍵の署名待ち')).toBeInTheDocument()
    expect(screen.getByText('このノードが預かっています')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'メール未設定' })).toBeInTheDocument()
  })
})
