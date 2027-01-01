import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import sampleMembers from '../../../../../../testdata/client/org-members.json' with { type: 'json' }
import { createApiClient } from '@/api/client'
import { ORG_DEFINITION } from '@/mock/fixtures'
import { phoneWidth } from '@/test/phoneWidth'
import { refreshQueries, renderApp } from '@/test/render'
import { createTestNode, TEST_DEVICE_ID } from '@/test/testDevice'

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
    // What Alice signs with, one line each, with when it was added.
    const signsWith = [...(await rowOf('ALICE')).getByText('Laptop').closest('ul')!.children]
    expect(signsWith).toHaveLength(sampleMembers.members.find(({ id }) => id === 'alice')!.devices.length)
    for (const line of signsWith) expect(line).toHaveTextContent(/Added .+ ago$/)
    expect((await rowOf('BOB')).getByText('No browser or app')).toBeInTheDocument()
    const seat = await rowOf('Dan (finance)')
    expect(seat.getByText('Not joined')).toBeInTheDocument()
    expect(seat.getByText('Ask about: invoices')).toBeInTheDocument()
    const outside = await rowOf('Erin (outside counsel)')
    expect(outside.getByText('Outside')).toBeInTheDocument()
    expect(outside.getByText('Erin (outside counsel) is not a member of the org: ALICE asks them and answers.')).toBeInTheDocument()
    const waits = within(await screen.findByRole('list', { name: 'Waiting for the root key' }))
    await waitFor(() => expect(waits.getByRole('listitem')).toHaveTextContent('Remove Carol’s “Laptop”'))
    expect(waits.getByText(/^It takes effect in Acme once it is approved there\. Received: .+ ago\.$/)).toBeInTheDocument()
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
    expect(screen.queryByText('Nothing found')).not.toBeInTheDocument()
    await pressFilter('Joined')
    expect(screen.getByText('Nothing found')).toBeInTheDocument()
  })

  it('lists the agents of the chart a press away, each with where they are and what they head', async () => {
    renderApp({ path: '/org?page=members', node: createTestNode({ members: true, chart: 'sample' }), enrolled: true })
    await people()
    await userEvent.click(screen.getByRole('button', { name: 'Agents' }))
    const agents = within(await screen.findByRole('list', { name: 'Agents' }))
    expect(agents.getAllByRole('listitem').map((row) => [...row.querySelectorAll('b, .participant-way, .mb-place > :not(.participant-way)')].map((part) => part.getAttribute('title') ?? part.textContent))).toEqual([
      ['Development lead', 'Product › Development', 'Web', 'Head'],
      ['App lead', 'Product › Development › App', 'Head'],
    ])
    expect(agents.getByText('Also heads Web')).toBeInTheDocument()
    expect(screen.queryByRole('list', { name: 'People' })).not.toBeInTheDocument()
    expect(screen.queryByRole('group', { name: 'Standing' })).not.toBeInTheDocument()
  })

  it('marks at the face what an agent is doing, offers a filter for each state there is, and keeps the words that were looked for', async () => {
    renderApp({ path: '/org?page=members', node: createTestNode({ members: true, chart: 'sample', timelines: true }), enrolled: true })
    await people()
    await userEvent.type(screen.getByRole('searchbox'), 'lead')
    await userEvent.click(screen.getByRole('button', { name: 'Agents' }))
    const agents = within(await screen.findByRole('list', { name: 'Agents' }))
    const row = (name: string) => within(agents.getByText(name).closest('li') as HTMLElement)
    expect(await row('App lead').findByRole('img', { name: 'Working' })).toBeInTheDocument()
    // No team of the sample has the development lead: nothing is known of them, which is not that they are idle.
    expect(row('Development lead').queryByRole('img')).not.toBeInTheDocument()
    const filters = within(await screen.findByRole('group', { name: 'State' }))
    expect(filters.getAllByRole('button').map((button) => button.textContent)).toEqual(['All', 'Working'].map((word) => expect.stringContaining(word)))
    await userEvent.click(filters.getByRole('button', { name: 'Working' }))
    expect(agents.getAllByRole('listitem').map((one) => one.querySelector('b')?.textContent)).toEqual(['App lead'])
    expect(agents.getByText('Development lead').closest('[inert]')).not.toBeNull()
    expect(screen.getByRole('searchbox')).toHaveValue('lead')
  })

  it('marks no agent and offers no filter while the teams cannot be read, and still lists them', async () => {
    const node = createTestNode({ members: true, chart: 'sample', timelines: true })
    const client = createApiClient((request) => (/\/teams\/[^/]+\/view$/.test(new URL(request.url, 'http://mock.local').pathname) ? refused(500)() : node.handle(request)))
    renderApp({ path: '/org?page=members', node, client, enrolled: true })
    await people()
    await userEvent.click(screen.getByRole('button', { name: 'Agents' }))
    const agents = within(await screen.findByRole('list', { name: 'Agents' }))
    expect(agents.getAllByRole('listitem')).toHaveLength(2)
    expect(agents.queryByRole('img')).not.toBeInTheDocument()
    expect(screen.queryByRole('group', { name: 'State' })).not.toBeInTheDocument()
  })

  it('says why the agents cannot be listed when the chart cannot be read, and reads it again on a press', async () => {
    let isRefusing = true
    const node = createTestNode({ members: true, chart: 'sample' })
    const client = createApiClient((request) => (isRefusing && new URL(request.url, 'http://mock.local').pathname.endsWith('/chart') ? refused(500)() : node.handle(request)))
    renderApp({ path: '/org?page=members', node, client, enrolled: true })
    await people()
    await userEvent.click(screen.getByRole('button', { name: 'Agents' }))
    await waitFor(() => expect(document.querySelector('.load-failed-mark')).toBeInTheDocument())
    const failed = within(document.querySelector('.load-failed-mark')?.closest('[role="alert"]') as HTMLElement)
    expect(screen.queryByText('This org has no agents.')).not.toBeInTheDocument()
    isRefusing = false
    await userEvent.click(failed.getByRole('button', { name: 'Load again' }))
    expect(within(await screen.findByRole('list', { name: 'Agents' })).getAllByRole('listitem')).toHaveLength(2)
  })

  it('draws rows in the place of the agents while the chart is read', async () => {
    const node = createTestNode({ members: true, chart: 'sample' })
    const client = createApiClient((request) => (new URL(request.url, 'http://mock.local').pathname.endsWith('/chart') ? new Promise<never>(() => undefined) : node.handle(request)))
    renderApp({ path: '/org?page=members', node, client, enrolled: true })
    await userEvent.click(await screen.findByRole('button', { name: 'Agents' }))
    await waitFor(() => expect(document.querySelectorAll('.mb-loading-row')).toHaveLength(7))
    expect(screen.queryByRole('list', { name: 'Agents' })).not.toBeInTheDocument()
  })

  it.each([['en', 'browser or CLI key', 'phone or app key'], ['ja', 'ブラウザや CLI の鍵', '電話・アプリの鍵']] as const)('says who makes each kind of key and never the name of its algorithm, in %s', async (locale, browser, app) => {
    const addedAt = new Date(Date.now() - 5_000).toISOString()
    const devices = [{ id: 'd-000000000001', label: 'One', keyKind: 'ed25519', addedAt }, { id: 'd-000000000002', label: 'Two', keyKind: 'p256', addedAt }]
    const { node, client } = answering({ org: 'acme', members: [{ id: 'bob', label: 'Bob', role: 'member', isHosted: false, devices }], seats: [], externals: [] })
    renderApp({ path: '/org?page=members', node, client, enrolled: true, locale })
    expect((await screen.findByText('One')).closest('li')).toHaveTextContent(browser)
    expect(screen.getByText('Two').closest('li')).toHaveTextContent(app)
    expect(document.body).not.toHaveTextContent(/Ed25519|P-256/)
  })

  it('says nothing of a sign-in that is set, and never an address', async () => {
    const { container } = renderApp({ path: '/org?page=members', node: createTestNode({ members: true }), enrolled: true })
    await rowOf('Carol')
    expect(screen.queryByText('Cannot sign in yet')).not.toBeInTheDocument()
    expect(container.textContent).not.toMatch(/@/)
  })

  it('marks this browser on the viewer’s own row alone, at the device its key is', async () => {
    const addedAt = new Date(Date.now() - 5_000).toISOString()
    const devices = [{ id: TEST_DEVICE_ID, label: 'Here', keyKind: 'ed25519', addedAt }, { id: 'd-000000000000', label: 'Elsewhere', keyKind: 'ed25519', addedAt }]
    const { node, client } = answering({ org: 'acme', members: ['alice', 'bob'].map((id) => ({ id, label: id, role: 'member', isHosted: false, devices })), seats: [], externals: [] }, { chart: 'sample' })
    renderApp({ path: '/org?page=members', node, client, enrolled: true })
    // The chart says that the viewer is Bob.
    const mark = await (await rowOf('bob')).findByText('This browser')
    expect(screen.getAllByText('This browser')).toEqual([mark])
    expect(mark.closest('li')).toHaveTextContent('Here')
    expect(mark.closest('li')).toHaveTextContent('Added just now')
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
    await user.click(screen.getByRole('button', { name: 'Load again' }))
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
    expect(screen.queryByRole('list', { name: 'Waiting for the root key' })).not.toBeInTheDocument()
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
    expect(carol.getByText('Cannot sign in yet')).toBeInTheDocument()
    expect(carol.getByText('Email not set')).toBeInTheDocument()
  })

  /** Three of the sample chart's people: the head of a unit at the top, someone in a unit, and one in none; the viewer is BOB. */
  const placed = { org: 'acme', members: [['alice', 'Alice', 'product'], ['bob', 'Bob', 'studio'], ['erin', 'Erin']].map(([id, label, unit]) => ({ id, label, role: 'member', isHosted: false, devices: [], ...(unit === undefined ? {} : { unit }) })), seats: [], externals: [{ id: 'fay', label: 'Fay', askAbout: [], answeredBy: [] }] }

  it('says where each one is and what they head, and which one the viewer is', async () => {
    const { node, client } = answering(placed, { chart: 'sample' })
    renderApp({ path: '/org?page=members', node, client, enrolled: true })
    expect(await (await rowOf('Bob')).findByText('You')).toBeInTheDocument()
    expect((await rowOf('Bob')).getByTitle('Product › Studio')).toBeInTheDocument()
    expect((await rowOf('Bob')).queryByText('Head')).not.toBeInTheDocument()
    expect((await rowOf('Alice')).getByTitle('Product')).toBeInTheDocument()
    expect((await rowOf('Alice')).getByText('Head')).toBeInTheDocument()
    expect(screen.getAllByText('You')).toHaveLength(1)
    // One in no unit stands at the top of the org.
    expect((await rowOf('Erin')).getByTitle('Acme')).toBeInTheDocument()
    // Someone outside stands nowhere in it, and is not found by its name.
    expect((await rowOf('Fay')).queryByTitle('Acme')).not.toBeInTheDocument()
    await userEvent.type(screen.getByRole('searchbox'), 'acme')
    expect(await shown()).toEqual(['Erin'])
  })

  it('looks through the whole way to the unit, and a row that does not fit folds away with what is in it', async () => {
    const { node, client } = answering(placed, { chart: 'sample' })
    renderApp({ path: '/org?page=members', node, client, enrolled: true })
    await (await rowOf('Bob')).findByText('You')
    await userEvent.type(screen.getByRole('searchbox'), 'product')
    expect(await shown()).toEqual(['Alice', 'Bob'])
    const erin = (await people()).getByText('Erin').closest('li')
    expect(erin).toHaveAttribute('aria-hidden', 'true')
    expect(erin?.firstElementChild).toHaveAttribute('inert')
  })

  it('offers a filter only for how someone stands, and lets go of one that nobody fits any more', async () => {
    const seat = { id: 'dan', label: 'Dan', askAbout: [], answeredBy: [] }
    const node = createTestNode({ members: true })
    let seats = [seat]
    const client = createApiClient(async (request) => (new URL(request.url, 'http://mock.local').pathname.endsWith('/members') ? Response.json({ ...placed, seats }) : node.handle(request)))
    renderApp({ path: '/org?page=members', node, client, enrolled: true })
    await people()
    const offered = () => within(screen.getByRole('group', { name: 'Standing' })).getAllByRole('button').map((button) => button.textContent)
    expect(offered()).toEqual(['All', 'Joined', 'Not joined', 'Outside'])
    await pressFilter('Not joined')
    expect(await shown()).toEqual(['Dan'])
    seats = []
    await refreshQueries(['members'])
    await waitFor(() => expect(offered()).toEqual(['All', 'Joined', 'Outside']))
    expect(await shown()).toEqual(['Alice', 'Bob', 'Erin', 'Fay'])
  })

  describe('whom and what a waiting change is about', () => {
    const at = '2026-01-01T00:00:00Z'
    const devicesOf = (...listed: ReadonlyArray<readonly [string, string]>) => listed.map(([id, label]) => ({ id, label, keyKind: 'ed25519', addedAt: at }))
    const member = (id: string, label: string, devices: ReturnType<typeof devicesOf> = []) => ({ id, label, role: 'member', isHosted: false, devices })
    const removal = (id: string, account: string, device: string) => ({ id, org: 'acme', kind: 'removeDevice', member: account, device, what: `remove ${device}`, receivedAt: at })
    /** Opens the page where the org's definition has these people and the seats of the list, or cannot be read. */
    const openWith = (answer: { members: ReturnType<typeof member>[]; seats?: unknown[]; held: unknown[] }, people?: ReadonlyArray<{ id: string; account: string }>, locale: 'en' | 'ja' = 'en') => {
      const node = createTestNode({ members: true })
      const client = createApiClient(async (request) => {
        const { pathname } = new URL(request.url, 'http://mock.local')
        if (pathname === '/api/orgs/acme/members') return Response.json({ org: 'acme', seats: [], externals: [], ...answer })
        if (pathname !== '/api/orgs/acme') return node.handle(request)
        if (people === undefined) return refused(500)()
        return Response.json({ ...ORG_DEFINITION, seats: answer.seats, people: people.map(({ id, account }) => ({ id, account, label: id, department: null, role: 'member' })) })
      })
      renderApp({ path: '/org?page=members', node, client, enrolled: true, locale })
    }
    const waits = /^(Waiting for the root key|組織の鍵の署名待ち)$/
    const lines = async () => within(await screen.findByRole('list', { name: waits })).getAllByRole('listitem').map((line) => line.querySelector('.mb-change')?.textContent)
    const marks = () => within(screen.getByRole('list', { name: waits })).getAllByRole('listitem').map((line) => line.querySelector('.kind-mark')?.getAttribute('data-kind'))
    const ALICE = member('owner', 'Alice', devicesOf(['d-1', 'Laptop'], ['d-2', 'Laptop'], ['d-3', 'Phone']))
    const joiner = { id: 'h5', org: 'acme', kind: 'addMember', member: 'owner', label: 'Someone new', what: 'add', receivedAt: at }

    it('is said by name, with the id where two have the same name and by the id alone where the page has none', async () => {
      openWith({ members: [ALICE], held: [removal('h1', 'alice', 'd-3'), removal('h2', 'alice', 'd-2'), removal('h3', 'alice', 'd-9'), removal('h4', 'zoe', 'd-3'), joiner] }, [{ id: 'owner', account: 'alice' }])
      await waitFor(async () => expect(await lines()).toEqual([
        'Remove Alice’s “Phone”',
        'Remove Alice’s “Laptop” (d-2)',
        'Remove device d-9 of Alice',
        'Remove device d-3 of zoe',
        'Add member Someone new (owner)',
      ]))
      expect(marks()).toEqual(['removed', 'removed', 'removed', 'removed', 'added'])
    })

    it('shows a hidden character in the name of a device, listed or new, as a question mark', async () => {
      const alice = member('owner', 'Alice', devicesOf(['d-3', 'Pho\u202Ene']))
      const renamed = { id: 'h1', org: 'acme', kind: 'renameDevice', member: 'alice', device: 'd-3', label: 'Wo\u200Brk', what: 'rename', receivedAt: at }
      openWith({ members: [alice], held: [renamed] }, [{ id: 'owner', account: 'alice' }])
      await waitFor(async () => expect(await lines()).toEqual(['Rename Alice’s “Pho?ne” to “Wo?rk”']))
    })

    it('is never somebody else, whose id reads like the account', async () => {
      const other = member('alice', 'Alina', devicesOf(['d-3', 'Tablet']))
      openWith({ members: [other, ALICE], held: [removal('h1', 'alice', 'd-3')] }, [{ id: 'alice', account: 'alina' }, { id: 'owner', account: 'alice' }])
      await waitFor(async () => expect(await lines()).toEqual(['Remove Alice’s “Phone”']))
    })

    it('stays as the node sent it where the org’s definition cannot be read', async () => {
      openWith({ members: [member('alice', 'Alina', devicesOf(['d-3', 'Tablet'])), ALICE], held: [removal('h1', 'alice', 'd-3')] })
      await waitFor(() => expect(screen.getByRole('list', { name: 'Waiting for the root key' })).toBeInTheDocument())
      await refreshQueries(['org-definition'])
      expect(await lines()).toEqual(['Remove device d-3 of alice'])
    })

    it.each([
      ['en', ['Add Alice’s browser or app “Tablet”', 'Remove Alice’s “Phone”', 'Rename Alice’s “Phone” to “Work”', 'Rename Alice’s “Laptop” (d-2) to “Work”']],
      ['ja', ['Aliceのブラウザやアプリ「Tablet」を追加', 'Aliceの「Phone」を削除', 'Aliceの「Phone」の名前を「Work」に変更', 'Aliceの「Laptop」（d-2）の名前を「Work」に変更']],
    ] as const)('names the device of a person, whose name stands in bold, for each change of one in %s', async (locale, said) => {
      const change = (id: string, kind: string, more: object) => ({ id, org: 'acme', kind, member: 'alice', what: kind, receivedAt: at, ...more })
      openWith({ members: [ALICE], held: [change('h1', 'addDevice', { device: 'd-7', label: 'Tablet' }), removal('h2', 'alice', 'd-3'), change('h3', 'renameDevice', { device: 'd-3', label: 'Work' }), change('h4', 'renameDevice', { device: 'd-2', label: 'Work' })] }, [{ id: 'owner', account: 'alice' }], locale)
      await waitFor(async () => expect(await lines()).toEqual(said))
      expect([...document.querySelectorAll('.mb-change > b')].map((name) => name.textContent)).toEqual(['Alice', 'Alice', 'Alice', 'Alice'])
    })

    it('names a seat among the seats, whoever has the same id, and marks an aim that moves as a change', async () => {
      const claim = { id: 'h1', org: 'acme', kind: 'claimSeat', member: 'dan', label: 'Firefox', device: 'd-7', what: 'claim', receivedAt: at }
      const aim = (id: string, moved: object) => ({ id, org: 'acme', kind: 'setAim', member: 'alice', team: 'app', epic: 'Launch', kpi: 'signups', what: 'aim', receivedAt: at, ...moved })
      openWith({ members: [member('dan', 'Daniel')], seats: [{ id: 'dan', label: 'Dan (finance)', askAbout: [], answeredBy: [] }], held: [claim, aim('h2', {}), aim('h3', { replaces: 'revenue' })] }, [{ id: 'dan', account: 'dan' }], 'ja')
      await waitFor(async () => expect((await lines())[0]).toContain('Dan (finance)'))
      expect((await lines())[0]).not.toContain('Daniel')
      expect(marks()).toEqual(['added', 'added', 'changed'])
    })

    it('names a seat once, also where its name reads as the id of another seat', async () => {
      const claim = { id: 'h1', org: 'acme', kind: 'claimSeat', member: 'dan', label: 'Firefox', device: 'd-7', what: 'claim', receivedAt: at }
      const seats = [{ id: 'dan', label: 'eve', askAbout: [], answeredBy: [] }, { id: 'eve', label: 'Eve (legal)', askAbout: [], answeredBy: [] }]
      openWith({ members: [], seats, held: [claim] }, [], 'ja')
      await waitFor(async () => expect(await lines()).toEqual(['まだ参加していない人 eve を、組織のメンバーにする（ブラウザやアプリ「Firefox」で参加）']))
    })
  })

  it('says who answers for a seat by name, and that the team’s owner answers when it names no one', async () => {
    const { node, client } = answering({
      org: 'acme',
      members: [{ id: 'bob', label: 'BOB', role: 'member', isHosted: false, devices: [] }],
      seats: [{ id: 'dan', label: 'Dan (finance)', askAbout: ['invoices'], answeredBy: ['bob'] }, { id: 'eve', label: 'Eve (legal)', askAbout: [], answeredBy: [] }],
      externals: [],
    })
    renderApp({ path: '/org?page=members', node, client, enrolled: true })
    expect((await rowOf('Dan (finance)')).getByText('Until Dan (finance) joins, BOB answers for them.')).toBeInTheDocument()
    const eve = await rowOf('Eve (legal)')
    expect(eve.getByText('Until Eve (legal) joins, the team’s owner answers for them.')).toBeInTheDocument()
    expect(eve.getByText('Nothing to ask about is stated.')).toBeInTheDocument()
  })

  it('says the way to a seat’s unit, no place where the chart lacks the unit, and never an id in place of a name', async () => {
    const seat = (id: string, unit?: string) => ({ id, label: id, department: 'ops', ...(unit === undefined ? {} : { unit }), askAbout: [], answeredBy: [] })
    const { node, client } = answering({ org: 'acme', members: [], seats: [seat('dan', 'dev'), seat('eve', 'gone'), seat('fay')], externals: [] }, { chart: 'sample' })
    renderApp({ path: '/org?page=members', node, client, enrolled: true })
    const seats = await people()
    const placeOf = (label: string) => within(seats.getByText(label).closest('li') as HTMLElement)
    expect(await placeOf('dan').findByTitle('Product › Development')).toBeInTheDocument()
    for (const seat of ['eve', 'fay']) expect(placeOf(seat).getByText(seat).parentElement).toHaveTextContent(new RegExp(`^${seat}$`))
    expect(document.querySelector('[aria-busy="true"]')).toBeNull()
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
    expect(await screen.findByText('このノードを動かしているマシンでの承認待ち')).toBeInTheDocument()
    expect(screen.getByText('ブラウザもアプリもありません')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: '未参加' })).toBeInTheDocument()
  })
})
