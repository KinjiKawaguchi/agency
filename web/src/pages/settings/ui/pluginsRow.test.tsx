import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import sample from '../../../../../testdata/plugins.sample.json' with { type: 'json' }
import type { PluginList } from '../../../../../bindings/PluginList'
import { createApiClient } from '@/api/client'
import type { MockNode } from '@/mock/node'
import { heldNode } from '@/test/heldNode'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'

/** The node's sample parses as the generated type says: the stand-in answers as the protocol is written. */
const SAMPLE: PluginList = sample.list as PluginList

/** The rows of the settings' Organization group, by their text. */
const orgRows = (): string[] => within(screen.getByRole('heading', { level: 2, name: /^(Organization|組織)$/ }).parentElement as HTMLElement).getAllByRole('button').map((row) => row.textContent ?? '')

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

/** The section of the open pane under a heading. */
const section = (name: string): HTMLElement => screen.getByRole('heading', { level: 2, name }).closest('section') as HTMLElement

describe('the plugins row of the settings', () => {
  it('stands after the history in the Organization group and says how many plugins are on, as the node said', async () => {
    renderApp({ path: '/settings', node: createTestNode({ members: true, history: 3, plugins: 'sample' }), enrolled: true })
    const row = await screen.findByRole('button', { name: /^Plugins/ })
    // Each of the three rows is offered once its own read answers, in any order: the order is the group's when all are there.
    await waitFor(() => expect(orgRows().map((text) => text.replace(/[\d›].*$|Could.*$/, ''))).toEqual(['Members', 'History', 'Plugins']))
    await waitFor(() => expect(row).toHaveTextContent('1 on'))
  })

  it('is not there, and neither is its pane, for a node that does not serve the plugins: nothing is asked of it', async () => {
    const node = createTestNode({ members: true, history: 3 })
    const { client, asked } = counted(node)
    renderApp({ path: '/settings?item=plugins', node, client, enrolled: true })
    await screen.findByRole('button', { name: /^History/ })
    expect(screen.queryByRole('button', { name: /^Plugins/ })).not.toBeInTheDocument()
    expect(screen.queryByRole('heading', { level: 2, name: 'On' })).not.toBeInTheDocument()
    expect(screen.queryByText(/attach a plugin/)).not.toBeInTheDocument()
    expect(asked.filter((call) => call.includes('/api/plugins'))).toEqual([])
  })

  it('is not there for a member the node hosts, who is not asked about the plugins', async () => {
    const node = createTestNode({ plugins: 'sample', guest: { member: 'dave', label: 'Dave' } })
    const { client, asked } = counted(node)
    renderApp({ path: '/settings', node, client, enrolled: true })
    await screen.findByRole('button', { name: /^Browsers and apps/ })
    expect(screen.queryByRole('button', { name: /^Plugins/ })).not.toBeInTheDocument()
    expect(asked.filter((call) => call.includes('/api/plugins'))).toEqual([])
  })

  it('is not there for a viewer the node refuses the plugins (403), and the members and the history stay', async () => {
    renderApp({ path: '/settings', node: createTestNode({ members: true, history: 3, plugins: 'sample', pluginsFailWith: 403 }), enrolled: true })
    await screen.findByRole('button', { name: /^History/ })
    await waitFor(() => expect(orgRows()).toHaveLength(2))
    expect(screen.queryByRole('button', { name: /^Plugins/ })).not.toBeInTheDocument()
  })

  it('shows a bar and no count, and in the pane only the first heading, until the node has answered', async () => {
    const node = createTestNode({ plugins: 'sample' })
    const { client, release } = heldNode(node, ['/api/plugins'])
    renderApp({ path: '/settings?item=plugins', node, client, enrolled: true })
    const first = await screen.findByRole('heading', { level: 2, name: 'On' })
    expect(first.closest('[role="status"]')).toHaveAttribute('aria-busy', 'true')
    expect(screen.queryByRole('heading', { level: 2, name: 'Can be turned on' })).not.toBeInTheDocument()
    expect(screen.queryByText('None.')).not.toBeInTheDocument()
    expect(screen.queryByText(/\d+ on/)).not.toBeInTheDocument()
    release()
    expect(await screen.findByRole('heading', { level: 2, name: 'Can be turned on' })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: /^Plugins/ })).toHaveTextContent('1 on')
  })

  it('lists the plugins that are on and the ones that can be turned on, with what each reads, its units and its keys by name', async () => {
    renderApp({ path: '/settings?item=plugins', node: createTestNode({ plugins: 'sample' }), enrolled: true })
    await screen.findByText('Uptime')
    const on = within(section('On'))
    expect(on.getByText('Uptime')).toBeInTheDocument()
    await waitFor(() => expect(on.getByText('Uptime').closest('.plugin-line')?.querySelector('.plugin-quiet')).toHaveTextContent(/^Whether an address answers, and how fast · Attached to: app$/))
    expect(on.queryByText(/Keys it uses/)).not.toBeInTheDocument()
    const off = within(section('Can be turned on'))
    expect(off.getByText('Dependency alerts')).toBeInTheDocument()
    expect(off.getByText('Keys it uses: Repository token (set)')).toBeInTheDocument()
    // A plugin whose keys the node could not tell says so, and nothing says it has none.
    expect(off.getByText('Release date').closest('.plugin-line')).toHaveTextContent('Its keys could not be read')
    expect(screen.getByText('To attach a plugin to a unit, open the unit’s State on the org screen.')).toBeInTheDocument()
    // Nothing in the pane but the switches changes anything.
    expect(screen.getByRole('button', { name: 'Turn off Uptime' })).toBeInTheDocument()
    expect(screen.getAllByRole('button', { name: /^Turn (on|off) / })).toHaveLength(3)
  })

  it('says it in Japanese, with the count of the plugins that are on', async () => {
    renderApp({ path: '/settings?item=plugins', node: createTestNode({ plugins: 'sample' }), enrolled: true, locale: 'ja' })
    await waitFor(() => expect(section('入れてあるもの')).toHaveTextContent('Uptime'))
    expect(section('入れられるもの')).toHaveTextContent('使う鍵: Repository token（設定済み）')
    expect(section('入れられるもの')).toHaveTextContent('使う鍵を読めませんでした')
    expect(screen.getByRole('button', { name: 'Uptimeを外す' })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: /^プラグイン/ })).toHaveTextContent('入れてある 1 つ')
  })

  it('says that none is on, and draws no second list where none is off', async () => {
    renderApp({ path: '/settings?item=plugins', node: createTestNode({ plugins: [] }), enrolled: true })
    await waitFor(() => expect(section('On')).toHaveTextContent('None.'))
    expect(screen.queryByRole('heading', { level: 2, name: 'Can be turned on' })).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: /^Plugins/ })).toHaveTextContent('0 on')
  })

  it('never puts a value the answer should not hold on screen', async () => {
    const [uptime, deps] = SAMPLE.plugins
    const poisoned = { ...deps, isOn: true, token: 'sk-test-1234', keys: [{ name: 'Repository token', isSet: true, value: 'sk-test-1234' }] }
    renderApp({ path: '/settings?item=plugins', node: createTestNode({ plugins: [uptime, poisoned] }), enrolled: true })
    await waitFor(() => expect(section('On')).toHaveTextContent('Dependency alerts'))
    expect(screen.getByRole('button', { name: /^Plugins/ })).toHaveTextContent('2 on')
    expect(document.body.textContent).not.toContain('sk-test-1234')
  })

  it('fails the whole list when one plugin cannot be read: the readable ones are not shown as the node’s list, no count is given, and reading again shows the whole list', async () => {
    const user = userEvent.setup()
    const [uptime, deps] = SAMPLE.plugins
    const node = createTestNode({ plugins: 'sample' })
    let isBroken = true
    const unreadable = new Response(JSON.stringify({ plugins: [uptime, { id: 'broken', reads: 'no label' }, deps] }), { status: 200, headers: { 'content-type': 'application/json' } })
    const { client } = counted(node, (path) => (isBroken && path === '/api/plugins' ? unreadable.clone() : undefined))
    renderApp({ path: '/settings?item=plugins', node, client, enrolled: true })
    const failed = await screen.findByRole('alert', {}, { timeout: 10_000 })
    expect(failed).toHaveTextContent('Could not be read.')
    expect(screen.queryByRole('button', { name: /^Turn (on|off) / })).not.toBeInTheDocument()
    expect(screen.queryByText('Uptime')).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: /^Plugins/ })).toHaveTextContent('Could not be read')
    expect(screen.getByRole('button', { name: /^Plugins/ })).not.toHaveTextContent(/\d+ on/)
    isBroken = false
    await user.click(within(failed).getByRole('button', { name: 'Read again' }))
    await waitFor(() => expect(section('On')).toHaveTextContent('Uptime'))
    expect(section('Can be turned on')).toHaveTextContent('Dependency alerts')
  })

  it('turns a plugin on: the node’s answer moves it to the plugins that are on, and the count follows', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/settings?item=plugins', node: createTestNode({ plugins: 'sample' }), enrolled: true })
    await user.click(await screen.findByRole('button', { name: 'Turn on Dependency alerts' }))
    await waitFor(() => expect(section('On')).toHaveTextContent('Dependency alerts'))
    expect(screen.getByRole('button', { name: /^Plugins/ })).toHaveTextContent('2 on')
    await user.click(screen.getByRole('button', { name: 'Turn off Uptime' }))
    await waitFor(() => expect(section('Can be turned on')).toHaveTextContent('Uptime'))
    expect(screen.getByRole('button', { name: /^Plugins/ })).toHaveTextContent('1 on')
  })

  it('names no unit for a plugin that is off, though the node keeps what it was attached to', async () => {
    const [, deps] = SAMPLE.plugins
    renderApp({ path: '/settings?item=plugins', node: createTestNode({ plugins: [{ ...deps, attachedTo: [{ org: 'acme', unit: 'app' }] }] }), enrolled: true })
    const off = await waitFor(() => section('Can be turned on'))
    expect(off).toHaveTextContent('Dependency alerts')
    expect(off).not.toHaveTextContent('Attached to')
  })

  it('holds the switch while it is sent, and says so', async () => {
    const user = userEvent.setup()
    const node = createTestNode({ plugins: 'sample' })
    let send: () => void = () => undefined
    const { client } = counted(node, (path, request) =>
      request.method === 'POST' && path.startsWith('/api/plugins/') ? new Promise<Response>((resolve) => (send = () => void node.handle(request).then(resolve))) : undefined,
    )
    renderApp({ path: '/settings?item=plugins', node, client, enrolled: true })
    await user.click(await screen.findByRole('button', { name: 'Turn on Dependency alerts' }))
    const held = await screen.findByRole('button', { name: 'Turning on' })
    expect(held).toBeDisabled()
    send()
    await waitFor(() => expect(section('On')).toHaveTextContent('Dependency alerts'))
  })

  it('says nothing of a switch the node answers 404, and reads the list again', async () => {
    const user = userEvent.setup()
    const node = createTestNode({ plugins: 'sample' })
    const { client, asked } = counted(node, (_path, request) => (request.method === 'POST' ? new Response(JSON.stringify({ error: 'No such plugin.' }), { status: 404, headers: { 'content-type': 'application/json' } }) : undefined))
    renderApp({ path: '/settings?item=plugins', node, client, enrolled: true })
    await user.click(await screen.findByRole('button', { name: 'Turn on Dependency alerts' }))
    await waitFor(() => expect(asked.filter((call) => call === 'GET /api/plugins')).toHaveLength(2))
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
    expect(section('Can be turned on')).toHaveTextContent('Dependency alerts')
  })

  it.each([
    [409, 'Could not switch it. The node did not accept it.'],
    [503, 'Could not switch it. The node could not answer just now.'],
  ])('says a failed switch (%i) in the agreed words, never the node’s, and leaves the plugin where it was', async (status, words) => {
    const user = userEvent.setup()
    renderApp({ path: '/settings?item=plugins', node: createTestNode({ plugins: 'sample', pluginSwitchFailsWith: status }), enrolled: true })
    await user.click(await screen.findByRole('button', { name: 'Turn on Dependency alerts' }))
    expect(await screen.findByRole('alert')).toHaveTextContent(words)
    expect(screen.queryByText(/could not be switched/)).not.toBeInTheDocument()
    expect(section('Can be turned on')).toHaveTextContent('Dependency alerts')
    expect(screen.getByRole('button', { name: /^Plugins/ })).toHaveTextContent('1 on')
  })

  it('says that the node cannot be reached when the switch gets no answer', async () => {
    const user = userEvent.setup()
    const node = createTestNode({ plugins: 'sample' })
    const { client } = counted(node, (path, request) => (request.method === 'POST' && path.startsWith('/api/plugins/') ? Promise.reject(new TypeError('Failed to fetch')) : undefined))
    renderApp({ path: '/settings?item=plugins', node, client, enrolled: true })
    await user.click(await screen.findByRole('button', { name: 'Turn on Dependency alerts' }))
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
    renderApp({ path: '/settings?item=plugins', node, client, enrolled: true })
    const button = await screen.findByRole('button', { name: 'Turn on Dependency alerts' })
    isDown = true
    await user.click(button)
    expect(await screen.findByText('Could not be read.')).toBeInTheDocument()
    expect(asked.filter((call) => call === 'GET /api/plugins').length).toBeGreaterThanOrEqual(2)
    expect(screen.queryByText(/Could not switch it/)).not.toBeInTheDocument()
    expect(screen.queryByText('Uptime')).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: /^Plugins/ })).toHaveTextContent('Could not be read')
  })

  it('says a failed read in the pane and in the row, and reads again only the plugins', async () => {
    const user = userEvent.setup()
    const node = createTestNode({ plugins: 'sample' })
    let isDown = true
    const { client, asked } = counted(node, (path) => (isDown && path === '/api/plugins' ? new Response(JSON.stringify({ error: 'down' }), { status: 503, headers: { 'content-type': 'application/json' } }) : undefined))
    renderApp({ path: '/settings?item=plugins', node, client, enrolled: true })
    const failed = await screen.findByRole('alert', {}, { timeout: 10_000 })
    expect(failed).toHaveTextContent('Could not be read.')
    expect(failed).not.toHaveTextContent('down')
    expect(screen.getByRole('button', { name: /^Plugins/ })).toHaveTextContent('Could not be read')
    isDown = false
    const before = asked.length
    await user.click(within(failed).getByRole('button', { name: 'Read again' }))
    await waitFor(() => expect(section('On')).toHaveTextContent('Uptime'))
    expect(asked.slice(before).filter((call) => call.startsWith('GET ')).every((call) => call === 'GET /api/plugins' || call.startsWith('GET /api/orgs/'))).toBe(true)
  })
})
