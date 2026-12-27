import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '../api/client'
import { phoneWidth } from '../test/phoneWidth'
import { renderApp } from '../test/render'
import { createTestNode } from '../test/testDevice'

/** The page's row under the organization in the main menu. */
const membersRow = () => screen.queryByRole('link', { name: 'Members' })
/** The chart is there for everyone, and is what opens for who does not have the page. */
const otherRow = () => waitFor(() => expect(screen.getByRole('link', { name: 'Org chart' })).toHaveAttribute('aria-current', 'page'))
/** The section of the open row that the heading names: the open row's own heading is not in a section. */
const section = async (name: string) =>
  within(
    await waitFor(() => {
      const found = screen.getAllByRole('heading', { level: 2, name }).map((heading) => heading.closest('section')).find((one) => one !== null)
      if (found === undefined) throw new Error(`no section named ${name} yet`)
      return found
    }),
  )
/** A node whose members answer is `answer`, whatever the sample says. */
const answering = (answer: unknown, options: Parameters<typeof createTestNode>[0] = {}) => {
  const node = createTestNode({ members: true, ...options })
  return { node, client: createApiClient(async (request) => (new URL(request.url, 'http://mock.local').pathname.endsWith('/members') ? new Response(JSON.stringify(answer), { headers: { 'content-type': 'application/json' } }) : node.handle(request))) }
}
const refused = (status: number) => (): Promise<Response> => Promise.resolve(new Response(JSON.stringify({ error: 'no' }), { status, headers: { 'content-type': 'application/json' } }))

describe('the owner’s members, on a page of the organization', () => {
  it('draws the whole list the node gives: members with their devices, open seats, external parties, and what waits for the root key', async () => {
    renderApp({ path: '/org?page=members', node: createTestNode({ members: true }), enrolled: true })
    expect(await screen.findByRole('link', { name: 'Members' })).toBeInTheDocument()
    const members = await section('People')
    expect(members.getByText('ALICE')).toBeInTheDocument()
    // Alice's three devices, with the kind of key each holds (a browser's key is Ed25519, an app's P-256).
    expect(members.getAllByText(/^Laptop, browser or CLI key, added /).length).toBeGreaterThan(0)
    expect(members.getByText(/^iPad, phone or app key, added /)).toBeInTheDocument()
    expect(members.getAllByText('No device yet.')).toHaveLength(1)
    const seats = await section('Open seats')
    expect(seats.getByText('Ask about:', { exact: false })).toBeInTheDocument()
    const externals = await section('External parties')
    expect(externals.getByText('Erin (outside counsel)')).toBeInTheDocument()
    expect(externals.getByText('Answered by ALICE')).toBeInTheDocument()
    const held = await section('Waiting for the root key')
    expect(held.getByText(/^Remove device d-2ad2694ace04 of carol, received /)).toBeInTheDocument()
  })

  it('says a hosted member is hosted by this node, with whether a sign-in is set, and never an address', async () => {
    const { container } = renderApp({ path: '/org?page=members', node: createTestNode({ members: true }), enrolled: true })
    const members = await section('People')
    expect(members.getByText('Hosted by this node · A sign-in is set', { exact: false })).toBeInTheDocument()
    expect(container.textContent).not.toMatch(/@/)
  })

  it('is a page under the organization in the menu for the owner, and the one that is open', async () => {
    renderApp({ path: '/org?page=members', node: createTestNode({ members: true }), enrolled: true })
    await section('People')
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
    expect(screen.getByText('No seat is open.')).toBeInTheDocument()
    expect(screen.getByText('The org has no external party.')).toBeInTheDocument()
    expect(screen.getByText('Nothing waits for the root key.')).toBeInTheDocument()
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
    expect(await screen.findByText('Hosted by this node · No sign-in is set yet')).toBeInTheDocument()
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
    const seats = await section('Open seats')
    expect(seats.getByText('Answered by BOB')).toBeInTheDocument()
    expect(seats.getByText('The team’s owner answers.')).toBeInTheDocument()
    expect(seats.getByText('Nothing to ask about is stated.')).toBeInTheDocument()
  })

  it('says of a seat placed in a unit the unit’s name alone, no place where the chart lacks the unit, and the department of a seat in none', async () => {
    const seat = (id: string, unit?: string) => ({ id, label: id, department: 'ops', ...(unit === undefined ? {} : { unit }), askAbout: [], answeredBy: [] })
    const { node, client } = answering({ org: 'acme', members: [], seats: [seat('dan', 'dev'), seat('eve', 'gone'), seat('fay')], externals: [] }, { chart: 'sample' })
    renderApp({ path: '/org?page=members', node, client, enrolled: true })
    const seats = await section('Open seats')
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
    const row = (await (await section('Open seats')).findByText('dan')).closest('li') as HTMLElement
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
    const seats = await section('Open seats')
    expect(await seats.findByRole('alert')).toHaveTextContent('the units')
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
    expect(screen.getByText('このノードが預かっています', { exact: false })).toBeInTheDocument()
  })
})
