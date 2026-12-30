import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import sample from '../../../../../testdata/plugins.sample.json' with { type: 'json' }
import type { PluginList } from '../../../../../bindings/PluginList'
import { createApiClient } from '@/api/client'
import type { MockNode } from '@/mock/node'
import { heldNode } from '@/test/heldNode'
import { currentQueryClient, renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { warmInbox } from '@/test/warmPages'

beforeAll(() => warmInbox())

/** The node's sample parses as the generated type says: the stand-in answers as the protocol is written. */
const SAMPLE: PluginList = sample.list as PluginList

/** The names of the pages under the organization in the main menu. */
const orgRows = (): string[] => within(screen.getByRole('list', { name: 'Organization' })).getAllByRole('link').map((row) => row.textContent ?? '')

/** A client for `node` that counts what it asks of each path, and answers some paths itself. */
function counted(node: MockNode, answer: (path: string, request: Request) => Response | Promise<Response> | undefined = () => undefined) {
  const asked: string[] = []
  const client = createApiClient(async (request) => {
    const path = new URL(request.url, 'http://mock.local').pathname
    asked.push(`${request.method} ${path}`)
    return answer(path, request) ?? node.handle(request)
  })
  return { client, asked }
}

/** The switch of a plugin, which has the plugin's name, and the plugin's own row. */
const switchOf = (name: string): HTMLElement => screen.getByRole('switch', { name })
const rowOf = (name: string): HTMLElement => switchOf(name).closest('.plugin') as HTMLElement
/** What the ⓘ of a name says. */
const behind = (label: string): HTMLElement => document.getElementById(screen.getByRole('button', { name: label }).getAttribute('aria-controls') ?? '') as HTMLElement

describe('the plugins page of the organization', () => {
  it('stands after the history under the organization in the menu', async () => {
    renderApp({ path: '/org', node: createTestNode({ members: true, history: 3, plugins: 'sample' }), enrolled: true })
    // Each is offered once its own read answers, in any order: the order is the list's when all are there.
    await screen.findByRole('link', { name: 'Plugins' })
    await waitFor(() => expect(orgRows().slice(0, 4)).toEqual(['Org chart', 'Members', 'History', 'Plugins']))
  })

  it('is not there, and neither is its pane, for a node that does not serve the plugins: nothing is asked of it', async () => {
    const node = createTestNode({ members: true, history: 3 })
    const { client, asked } = counted(node)
    renderApp({ path: '/org?page=plugins', node, client, enrolled: true })
    await screen.findByRole('link', { name: 'History' })
    expect(screen.queryByRole('link', { name: 'Plugins' })).not.toBeInTheDocument()
    expect(screen.queryByRole('heading', { name: 'Plugins of this node' })).not.toBeInTheDocument()
    expect(asked.filter((call) => call.includes('/api/plugins'))).toEqual([])
  })

  it('is not there for a member the node hosts, who is not asked about the plugins', async () => {
    const node = createTestNode({ plugins: 'sample', guest: { member: 'dave', label: 'Dave' } })
    const { client, asked } = counted(node)
    const { history } = renderApp({ path: '/org?page=plugins', node, client, enrolled: true })
    await waitFor(() => expect(history.location.pathname).toBe('/desk'))
    await screen.findByRole('link', { name: /^Inbox/ })
    expect(screen.queryByRole('link', { name: 'Plugins' })).not.toBeInTheDocument()
    expect(asked.filter((call) => call.includes('/api/plugins'))).toEqual([])
  })

  it('is not there for a viewer the node refuses the plugins (403), and the members and the history stay', async () => {
    renderApp({ path: '/org', node: createTestNode({ members: true, history: 3, plugins: 'sample', pluginsFailWith: 403 }), enrolled: true })
    await screen.findByRole('link', { name: 'History' })
    await screen.findByRole('link', { name: 'Members' })
    expect(screen.queryByRole('link', { name: 'Plugins' })).not.toBeInTheDocument()
  })

  it('shows four loading rows until the node has answered', async () => {
    const node = createTestNode({ plugins: 'sample' })
    const { client, release } = heldNode(node, ['/api/plugins'])
    renderApp({ path: '/org?page=plugins', node, client, enrolled: true })
    await waitFor(() => expect(document.querySelectorAll('.plugin-loading .skeleton')).toHaveLength(4))
    expect(document.querySelector('.plugin-loading')).toHaveAttribute('aria-busy', 'true')
    expect(screen.queryByRole('heading', { name: 'Plugins of this node' })).not.toBeInTheDocument()
    expect(screen.queryByRole('switch')).not.toBeInTheDocument()
    expect(screen.queryByText('There are no plugins')).not.toBeInTheDocument()
    release()
    expect(await screen.findByRole('switch', { name: 'Uptime' })).toBeInTheDocument()
  })

  it('is one list in the node’s order, each with its switch and, behind a mark, what it reads', async () => {
    renderApp({ path: '/org?page=plugins', node: createTestNode({ plugins: 'sample' }), enrolled: true })
    await screen.findByRole('switch', { name: 'Uptime' })
    expect(screen.getAllByRole('switch').map((one) => one.closest('.plugin')?.querySelector('b')?.textContent)).toEqual(['Uptime', 'Dependency alerts', 'Release date'])
    expect(screen.getAllByRole('switch').map((one) => one.getAttribute('aria-checked'))).toEqual(['true', 'false', 'false'])
    expect(behind('About Uptime')).toHaveTextContent('Whether an address answers, and how fast')
    expect(behind('About Plugins of this node')).toHaveTextContent('While a plugin is on, a team can take the numbers it reads as targets.')
  })

  it('has the teams that use a plugin under it, and each opens the team', async () => {
    const user = userEvent.setup()
    const { history } = renderApp({ path: '/org?page=plugins', node: createTestNode({ plugins: 'sample' }), enrolled: true })
    await screen.findByRole('switch', { name: 'Uptime' })
    const team = await within(rowOf('Uptime')).findByRole('link', { name: 'app' })
    await user.click(team)
    expect(history.location.pathname).toBe('/org/acme/app')
  })

  it('names the org of a team only where the teams are in more than one', async () => {
    const [uptime] = SAMPLE.plugins
    const attachedTo = [{ org: 'acme', unit: 'app' }, { org: 'lab', unit: 'bench' }]
    renderApp({ path: '/org?page=plugins', node: createTestNode({ plugins: [{ ...uptime, attachedTo }] }), enrolled: true })
    await screen.findByRole('switch', { name: 'Uptime' })
    await waitFor(() => expect(within(rowOf('Uptime')).getAllByRole('link').map((link) => link.textContent)).toEqual([expect.stringMatching(/^\S.* \/ app$/), expect.stringMatching(/^\S.* \/ bench$/)]))
  })

  it('has a row for each key of a plugin that is on: set, or not set and how to set it, and never of one that is off', async () => {
    const [uptime, deps, release] = SAMPLE.plugins
    const keys = [{ name: 'Repository token', isSet: true }, { name: 'Mail token', isSet: false }]
    renderApp({ path: '/org?page=plugins', node: createTestNode({ plugins: [{ ...uptime, keys }, { ...deps, isOn: false }, { ...release, isOn: true }] }), enrolled: true })
    await screen.findByRole('switch', { name: 'Uptime' })
    const rows = within(rowOf('Uptime')).getAllByRole('listitem').map((row) => row.querySelector(':scope > span')?.textContent)
    expect(rows.slice(0, 2)).toEqual(['Repository token', 'Mail token'])
    expect(within(rowOf('Uptime')).getAllByText(/^(Set|Not set)$/).map((badge) => badge.textContent)).toEqual(['Set', 'Not set'])
    expect(behind('How to set Mail token')).toHaveTextContent('Its value is never shown here.')
    expect(screen.queryByRole('button', { name: 'How to set Repository token' })).not.toBeInTheDocument()
    expect(rowOf('Dependency alerts')).not.toHaveTextContent('Repository token')
    // A plugin whose keys the node could not tell says so, and nothing says it has none.
    expect(rowOf('Release date')).toHaveTextContent('Its keys could not be read')
  })

  it('says it in Japanese', async () => {
    const [uptime] = SAMPLE.plugins
    renderApp({ path: '/org?page=plugins', node: createTestNode({ plugins: [{ ...uptime, keys: [{ name: 'Repository token', isSet: true }, { name: 'Mail token', isSet: false }] }] }), enrolled: true, locale: 'ja' })
    expect(await screen.findByRole('region', { name: 'このノードのプラグイン' })).toBeInTheDocument()
    await screen.findByRole('switch', { name: 'Uptime' })
    expect(rowOf('Uptime')).toHaveTextContent('Repository token設定済み')
    expect(rowOf('Uptime')).toHaveTextContent('Mail token未設定')
    // The rows of the menu come by themselves, before or after the page.
    expect(await screen.findByRole('link', { name: 'プラグイン' })).toHaveAttribute('aria-current', 'page')
  })

  it('says that there are none where the node has none', async () => {
    renderApp({ path: '/org?page=plugins', node: createTestNode({ plugins: [] }), enrolled: true })
    expect(await screen.findByText('There are no plugins')).toBeInTheDocument()
    expect(screen.queryByRole('switch')).not.toBeInTheDocument()
  })

  it('never puts a value the answer should not hold on screen', async () => {
    const [uptime, deps] = SAMPLE.plugins
    const poisoned = { ...deps, isOn: true, token: 'sk-test-1234', keys: [{ name: 'Repository token', isSet: true, value: 'sk-test-1234' }] }
    renderApp({ path: '/org?page=plugins', node: createTestNode({ plugins: [uptime, poisoned] }), enrolled: true })
    expect(await screen.findByText('Repository token')).toBeInTheDocument()
    expect(document.body.innerHTML).not.toContain('sk-test-1234')
  })

  it('fails the whole list when one plugin cannot be read: the readable ones are not shown as the node’s list, and reading again shows the whole list', async () => {
    const user = userEvent.setup()
    const [uptime, deps] = SAMPLE.plugins
    const node = createTestNode({ plugins: 'sample' })
    let isBroken = true
    const unreadable = new Response(JSON.stringify({ plugins: [uptime, { id: 'broken', reads: 'no label' }, deps] }), { status: 200, headers: { 'content-type': 'application/json' } })
    const { client } = counted(node, (path) => (isBroken && path === '/api/plugins' ? unreadable.clone() : undefined))
    renderApp({ path: '/org?page=plugins', node, client, enrolled: true })
    const failed = await screen.findByRole('alert', {}, { timeout: 10_000 })
    expect(failed).toHaveTextContent('The node could not answer just now. Try again in a moment.')
    expect(screen.queryByRole('switch')).not.toBeInTheDocument()
    expect(screen.queryByText('Uptime')).not.toBeInTheDocument()
    isBroken = false
    await user.click(within(failed).getByRole('button', { name: 'Load again' }))
    await screen.findByRole('switch', { name: 'Uptime' })
    expect(switchOf('Dependency alerts')).toBeInTheDocument()
  })

  it('turns a plugin on and off, and each keeps its place', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/org?page=plugins', node: createTestNode({ plugins: 'sample' }), enrolled: true })
    await user.click(await screen.findByRole('switch', { name: 'Dependency alerts' }))
    await waitFor(() => expect(switchOf('Dependency alerts')).toBeChecked())
    await user.click(switchOf('Uptime'))
    await waitFor(() => expect(switchOf('Uptime')).not.toBeChecked())
    expect(screen.getAllByRole('switch').map((one) => one.closest('.plugin')?.querySelector('b')?.textContent)).toEqual(['Uptime', 'Dependency alerts', 'Release date'])
  })

  it('keeps the teams of a plugin that is off, paler, since the node keeps them', async () => {
    const [, deps] = SAMPLE.plugins
    renderApp({ path: '/org?page=plugins', node: createTestNode({ plugins: [{ ...deps, attachedTo: [{ org: 'acme', unit: 'app' }] }] }), enrolled: true })
    await screen.findByRole('switch', { name: 'Dependency alerts' })
    expect(rowOf('Dependency alerts')).toHaveAttribute('data-off')
    expect(await within(rowOf('Dependency alerts')).findByRole('link', { name: 'app' })).toHaveAttribute('href', '/org/acme/app')
  })

  it('holds the switch as the node last said while a press is sent, and says so', async () => {
    const user = userEvent.setup()
    const node = createTestNode({ plugins: 'sample' })
    let send: () => void = () => undefined
    const { client, asked } = counted(node, (path, request) =>
      request.method === 'POST' && path.startsWith('/api/plugins/') ? new Promise<Response>((resolve) => (send = () => void node.handle(request).then(resolve))) : undefined,
    )
    renderApp({ path: '/org?page=plugins', node, client, enrolled: true })
    await user.click(await screen.findByRole('switch', { name: 'Dependency alerts' }))
    expect(await screen.findByText('Turning on')).toHaveAttribute('role', 'status')
    expect(switchOf('Dependency alerts')).not.toBeChecked()
    await user.click(switchOf('Dependency alerts'))
    expect(asked.filter((call) => call.startsWith('POST '))).toHaveLength(1)
    send()
    await waitFor(() => expect(switchOf('Dependency alerts')).toBeChecked())
    expect(screen.queryByText('Turning on')).not.toBeInTheDocument()
  })

  it('says nothing of a switch the node answers 404, and reads the list again', async () => {
    const user = userEvent.setup()
    const node = createTestNode({ plugins: 'sample' })
    const { client, asked } = counted(node, (_path, request) => (request.method === 'POST' ? new Response(JSON.stringify({ error: 'No such plugin.' }), { status: 404, headers: { 'content-type': 'application/json' } }) : undefined))
    renderApp({ path: '/org?page=plugins', node, client, enrolled: true })
    const turnOn = await screen.findByRole('switch', { name: 'Dependency alerts' })
    // The menu and the page both read the list as they open.
    await waitFor(() => expect(currentQueryClient().isFetching()).toBe(0))
    const readsOfList = () => asked.filter((call) => call === 'GET /api/plugins').length
    const before = readsOfList()
    await user.click(turnOn)
    await waitFor(() => expect(readsOfList()).toBe(before + 1))
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
    expect(switchOf('Dependency alerts')).not.toBeChecked()
  })

  it.each([
    [409, 'Could not switch it. The node did not accept it.'],
    [503, 'Could not switch it. The node could not answer just now.'],
  ])('says a failed switch (%i) in the agreed words, never the node’s, and leaves the plugin where it was', async (status, words) => {
    const user = userEvent.setup()
    renderApp({ path: '/org?page=plugins', node: createTestNode({ plugins: 'sample', pluginSwitchFailsWith: status }), enrolled: true })
    await user.click(await screen.findByRole('switch', { name: 'Dependency alerts' }))
    expect(await screen.findByRole('alert')).toHaveTextContent(words)
    expect(screen.queryByText(/could not be switched/)).not.toBeInTheDocument()
    expect(switchOf('Dependency alerts')).not.toBeChecked()
  })

  it('says that the node cannot be reached when the switch gets no answer', async () => {
    const user = userEvent.setup()
    const node = createTestNode({ plugins: 'sample' })
    const { client } = counted(node, (path, request) => (request.method === 'POST' && path.startsWith('/api/plugins/') ? Promise.reject(new TypeError('Failed to fetch')) : undefined))
    renderApp({ path: '/org?page=plugins', node, client, enrolled: true })
    await user.click(await screen.findByRole('switch', { name: 'Dependency alerts' }))
    expect(await screen.findByRole('alert')).toHaveTextContent('Could not switch it. The node cannot be reached.')
  })

  it('reads the list again, with no sentence, when the plugin is no longer the node’s; and keeps no list behind a read that then fails', async () => {
    const user = userEvent.setup()
    const node = createTestNode({ plugins: 'sample' })
    let isDown = false
    const { client, asked } = counted(node, (path, request) => {
      if (request.method === 'POST') return new Response(JSON.stringify({ error: 'No such plugin.' }), { status: 404, headers: { 'content-type': 'application/json' } })
      return isDown && path === '/api/plugins' ? new Response(JSON.stringify({ error: 'down' }), { status: 503, headers: { 'content-type': 'application/json' } }) : undefined
    })
    renderApp({ path: '/org?page=plugins', node, client, enrolled: true })
    const button = await screen.findByRole('switch', { name: 'Dependency alerts' })
    isDown = true
    await user.click(button)
    expect(await screen.findByText('The node could not answer just now. Try again in a moment.')).toBeInTheDocument()
    expect(asked.filter((call) => call === 'GET /api/plugins').length).toBeGreaterThanOrEqual(2)
    expect(screen.queryByText(/Could not switch it/)).not.toBeInTheDocument()
    expect(screen.queryByText('Uptime')).not.toBeInTheDocument()
  })

  it('says a failed read in the pane and in the row, and reads again only the plugins', async () => {
    const user = userEvent.setup()
    const node = createTestNode({ plugins: 'sample' })
    let isDown = true
    const { client, asked } = counted(node, (path) => (isDown && path === '/api/plugins' ? new Response(JSON.stringify({ error: 'down' }), { status: 503, headers: { 'content-type': 'application/json' } }) : undefined))
    renderApp({ path: '/org?page=plugins', node, client, enrolled: true })
    const failed = await screen.findByRole('alert', {}, { timeout: 10_000 })
    expect(failed).toHaveTextContent('The node could not answer just now. Try again in a moment.')
    expect(failed).not.toHaveTextContent('down')
    isDown = false
    const before = asked.length
    await user.click(within(failed).getByRole('button', { name: 'Load again' }))
    await screen.findByRole('switch', { name: 'Uptime' })
    expect(asked.slice(before).filter((call) => call.startsWith('GET ')).every((call) => call === 'GET /api/plugins' || call.startsWith('GET /api/orgs/'))).toBe(true)
  })
})

describe('the mark on a team whose numbers a rule of the plugin does not allow', () => {
  const marks = () => screen.queryAllByRole('img', { name: 'A rule is not kept' })
  const [uptime, deps] = SAMPLE.plugins
  const attachedTo = [{ org: 'acme', unit: 'app' }, { org: 'acme', unit: 'dev' }]
  const attachments = [
    { unit: 'app', plugin: 'uptime', state: 'ok', broken: 1, unknown: 0 },
    { unit: 'dev', plugin: 'uptime', state: 'ok', broken: 0, unknown: 1 },
    { unit: 'dev', plugin: 'deps', state: 'ok', broken: 2, unknown: 0 },
  ]

  it('is on that team alone, under that plugin', async () => {
    renderApp({ path: '/org?page=plugins', node: createTestNode({ plugins: [{ ...uptime, attachedTo }, { ...deps, isOn: true, attachedTo }], orgAttachments: attachments }), enrolled: true })
    await waitFor(() => expect(marks()).toHaveLength(2))
    expect(marks().map((mark) => mark.closest('a')?.getAttribute('href'))).toEqual(['/org/acme/app', '/org/acme/dev'])
    expect(marks().map((mark) => mark.closest('.plugin')?.querySelector('b')?.textContent)).toEqual(['Uptime', 'Dependency alerts'])
  })

  it('is not there while the plugin is off, of which nothing is asked', async () => {
    const node = createTestNode({ plugins: [{ ...uptime, isOn: false, attachedTo }], orgAttachments: attachments })
    const { client, asked } = counted(node)
    renderApp({ path: '/org?page=plugins', node, client, enrolled: true })
    await screen.findByRole('switch', { name: 'Uptime' })
    await waitFor(() => expect(within(rowOf('Uptime')).getAllByRole('link')).toHaveLength(2))
    await waitFor(() => expect(currentQueryClient().isFetching()).toBe(0))
    expect(marks()).toEqual([])
    expect(asked).not.toContain('GET /api/orgs/acme/plugins')
  })

  it('is not there where the marks could not be read, and the list stays', async () => {
    const node = createTestNode({ plugins: [{ ...uptime, attachedTo }], orgAttachments: attachments })
    const { client, asked } = counted(node, (path) => (path === '/api/orgs/acme/plugins' ? new Response(JSON.stringify({ error: 'down' }), { status: 503, headers: { 'content-type': 'application/json' } }) : undefined))
    renderApp({ path: '/org?page=plugins', node, client, enrolled: true })
    await waitFor(() => expect(asked).toContain('GET /api/orgs/acme/plugins'))
    expect(switchOf('Uptime')).toBeChecked()
    expect(marks()).toEqual([])
  })
})
