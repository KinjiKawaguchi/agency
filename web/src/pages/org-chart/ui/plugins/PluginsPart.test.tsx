import { cleanup, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import sample from '../../../../../../testdata/plugins.sample.json' with { type: 'json' }
import { createApiClient } from '@/api/client'
import { FilesLostError } from '@/api/errors'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { warmUnitPages } from '@/test/warmPages'

beforeAll(() => Promise.all([warmUnitPages(['goal']), import('./PluginsPart')]))

const [own] = sample.unit.panels
const open = (unit: string, options: Parameters<typeof createTestNode>[0] = {}, locale: 'en' | 'ja' = 'en') => {
  const node = createTestNode({ chart: 'sample', now: new Date('2026-11-24T12:00:00Z'), plugins: 'sample', unitPanels: 'sample', ...options })
  return renderApp({ path: `/org/acme/${unit}?tab=goal`, locale, node, client: createApiClient((request) => node.handle(request)), enrolled: true })
}
/** The row of a plugin, folded as it is given. */
const row = async (name: string, index = 0) => within((await screen.findAllByRole('listitem', { name }))[index] as HTMLElement)
/** The same row, opened by a press on the plugin's name. */
const opened = async (name: string, index = 0) => {
  const found = await row(name, index)
  await userEvent.click(found.getByRole('button', { name }))
  return found
}
const withState = (changes: Record<string, unknown>) => [{ ...own, ...changes }]

describe('a unit’s plugins on its page', () => {
  it('are one row each, folded: the name, with what it reads and how often behind the ⓘ', async () => {
    open('app', { unitPanels: [own] })
    const uptime = await row('Uptime')
    expect(uptime.getByRole('button', { name: 'Uptime' })).toHaveAttribute('aria-expanded', 'false')
    expect(uptime.getByRole('button', { name: 'About “Uptime”' })).toBeInTheDocument()
    expect(uptime.getByText('Whether an address answers, and how fast, every hour.')).toBeInTheDocument()
    expect(uptime.queryByText('Answered 200 in 2.4 s')).not.toBeInTheDocument()
  })

  it('open on the other rules and plugin details while showing broken rules once', async () => {
    const rules = [...(own?.rules ?? []), { ...own?.rules[0], rule: 'available', label: 'Address available', state: 'ok' }]
    open('app', { unitPanels: withState({ rules }) })
    const uptime = await opened('Uptime')
    expect(within(uptime.getByRole('list', { name: 'Rules to keep' })).getByText('Address available')).toBeInTheDocument()
    const [broken] = uptime.getAllByText('Answers within')
    expect(uptime.getAllByText('Answers within')).toHaveLength(1)
    expect(broken?.closest('.unit-plugin-broken')).toHaveTextContent('Now 2.4 s · Limit 2 s')
    expect(await uptime.findByText('Answered 200 in 2.4 s')).toBeInTheDocument()
    await userEvent.click(uptime.getByRole('button', { name: 'Uptime' }))
    expect(uptime.getByRole('button', { name: 'Uptime' })).toHaveAttribute('aria-expanded', 'false')
    expect(uptime.queryByRole('list', { name: 'Rules to keep' })).not.toBeInTheDocument()
  })

  it('do not open on nothing: a plugin whose table has no row, and which keeps every rule, has a name and no button', async () => {
    open('app', { unitPanels: withState({ rules: [], parts: [{ type: 'table', columns: ['Address'], rows: [] }] }) })
    const uptime = await row('Uptime')
    await waitFor(() => expect(uptime.queryByRole('button', { name: 'Uptime' })).not.toBeInTheDocument())
    expect(uptime.getByText('Uptime')).toBeInTheDocument()
  })

  it('say where a plugin of an upper unit is attached, and why its answer cannot be read when the node has none', async () => {
    open('app')
    const reference = await row('Uptime', 1)
    expect(reference.getByText('Attached to Product')).toBeInTheDocument()
    expect(reference.getByText('Cannot be read: the plugin’s settings changed, so attach it again.')).toBeInTheDocument()
  })

  it('bar the body alone while the first read has not ended, and draw no figure of its own', async () => {
    open('app', { unitPanels: withState({ state: 'waiting', readAt: undefined, parts: undefined }) })
    const uptime = await opened('Uptime')
    expect(uptime.queryByText(/Cannot be read/)).not.toBeInTheDocument()
    expect(uptime.queryByText('Answered 200 in 2.4 s')).not.toBeInTheDocument()
    await waitFor(() => expect(document.querySelector('.unit-plugin-detail [aria-busy="true"]')).not.toBeNull())
  })

  it('say on the row that the last good answer is not current and when it was read, and draw it once opened', async () => {
    open('app', { unitPanels: withState({ state: 'stale', readAt: '2026-11-24T09:30:00Z' }) })
    const uptime = await row('Uptime')
    expect(uptime.getByText(/^This was read .*Nov 24.*\. It cannot be read now\.$/)).toBeInTheDocument()
    expect(await (await opened('Uptime')).findByText('Answered 200 in 2.4 s')).toBeInTheDocument()
  })

  it('say a stale answer is not current when the node gave no time for it, and make none up', async () => {
    open('app', { unitPanels: withState({ state: 'stale', readAt: undefined }) })
    expect((await row('Uptime')).getByText('This is the last answer that was read. It cannot be read now.')).toBeInTheDocument()
  })

  it.each([
    ['timedOut', 'Cannot be read: the plugin did not answer in time.'],
    ['failed', 'Cannot be read: the plugin could not read it.'],
    ['badAnswer', 'Cannot be read: the node did not take the plugin’s answer.'],
    ['keyMissing', 'Cannot be read: a key the plugin uses is not set on the node.'],
    ['settingsChanged', 'Cannot be read: the plugin’s settings changed, so attach it again.'],
  ])('say on the row why a plugin whose read ended as %s cannot be read, with no part of it', async (reason, words) => {
    open('app', { unitPanels: withState({ state: 'unreadable', reason, readAt: undefined }) })
    const uptime = await row('Uptime')
    expect(uptime.getByText(words)).toBeInTheDocument()
    expect(uptime.queryByText('Answered 200 in 2.4 s')).not.toBeInTheDocument()
    expect(uptime.queryByRole('button', { name: 'Uptime' })).not.toBeInTheDocument()
  })

  it('say only that it cannot be read for a reason the page does not know, or none, and open on nothing where there is nothing', async () => {
    open('app', { unitPanels: [{ ...own, state: 'unreadable', reason: 'melted', parts: undefined, rules: [] }] })
    const uptime = await row('Uptime')
    expect(uptime.getByText('Cannot be read')).toBeInTheDocument()
    expect(uptime.queryByRole('button', { name: 'Uptime' })).not.toBeInTheDocument()
  })

  it('draw a state it does not know as one that cannot be read, never as current', async () => {
    open('app', { unitPanels: withState({ state: 'paused' }) })
    const uptime = await row('Uptime')
    expect(uptime.getByText('Cannot be read')).toBeInTheDocument()
    expect(uptime.queryByText('Answered 200 in 2.4 s')).not.toBeInTheDocument()
    expect(uptime.queryByRole('button', { name: 'Uptime' })).not.toBeInTheDocument()
  })

  it('draw an address in a plugin’s text as text, never as a link, and no mock', async () => {
    const parts = [
      { type: 'text', title: 'Status page', text: 'See https://status.example.com for more' },
      { type: 'mock', title: 'A page', html: '<p>hello</p>', fallback: 'A fallback' },
    ]
    open('app', { unitPanels: withState({ parts }) })
    const uptime = await opened('Uptime')
    // What draws the plugin's texts is fetched when a row is opened: it is here at once only where another test brought it.
    expect(await uptime.findByText('See https://status.example.com for more')).toBeInTheDocument()
    expect(uptime.queryByRole('link')).not.toBeInTheDocument()
    expect(uptime.queryByText('A page')).not.toBeInTheDocument()
  })

  it('give each cell of a table the header it answers to, so that a narrow screen can read "header: value"', async () => {
    const parts = [{ type: 'table', columns: ['Repository', 'Alerts', 'Updates'], rows: [['acme-py', 'off', '5 open']] }]
    open('app', { unitPanels: withState({ parts }) })
    const uptime = await opened('Uptime')
    expect(await uptime.findByText('off')).toHaveAttribute('data-label', 'Alerts')
    expect(uptime.getByText('5 open')).toHaveAttribute('data-label', 'Updates')
  })

  it('draw the tone the node gave a text and a cell, and none where it gave none', async () => {
    const parts = [
      { type: 'text', text: '3 break a rule.', tone: 'warn' },
      { type: 'text', text: 'All is read.' },
      { type: 'table', columns: ['Repository', 'Alerts'], rows: [['acme-py', 'off'], ['acme-js', 'none']], tones: [{ row: 0, column: 1, tone: 'warn' }, { row: 1, column: 1, tone: 'good' }] },
    ]
    open('app', { unitPanels: withState({ parts }) })
    const uptime = await opened('Uptime')
    expect(await uptime.findByText('3 break a rule.')).toHaveClass('is-warn')
    expect(uptime.getByText('All is read.')).not.toHaveClass('is-warn', 'is-good')
    expect(uptime.getByText('off')).toHaveClass('is-warn')
    expect(uptime.getByText('none')).toHaveClass('is-good')
    expect(uptime.getByText('acme-py').closest('th')).not.toHaveClass('is-warn')
  })

  it('offer the settings on a plugin attached to the unit and none on one of a unit above, and the add where a plugin can be attached', async () => {
    const attachable = { id: 'plain', label: 'Plain', reads: 'Reads plain', provider: 'node', isOn: true, keys: [], settings: [], rules: [], attachedTo: [] }
    open('app', { plugins: [attachable], unitPanels: sample.unit.panels })
    const [mine, reference] = await Promise.all([row('Uptime', 0), row('Uptime', 1)])
    expect(mine.getByRole('button', { name: 'Settings of Uptime' })).toBeInTheDocument()
    expect(reference.queryByRole('button', { name: /Settings/ })).not.toBeInTheDocument()
    expect(reference.queryByRole('button', { name: 'Remove from the unit' })).not.toBeInTheDocument()
    expect(await screen.findByRole('button', { name: 'Add a plugin' })).toBeInTheDocument()
  })

  it.each(['onBroken', 'limits'])('offer no settings on a panel that left out %s, as a save would drop what it holds, and still the way to take it away', async (member) => {
    open('app', { unitPanels: [{ ...own, [member]: undefined }] })
    const uptime = await row('Uptime')
    expect(uptime.queryByRole('button', { name: /Settings/ })).not.toBeInTheDocument()
    await userEvent.click(uptime.getByRole('button', { name: 'Remove from the unit' }))
    expect(await screen.findByRole('alertdialog', { name: 'Detach Uptime from App?' }, { timeout: 5000 })).toBeInTheDocument()
  })

  it('open the settings beside their button, which closes them again, as Escape does', async () => {
    open('app', { unitPanels: [own] })
    const button = (await row('Uptime')).getByRole('button', { name: 'Settings of Uptime' })
    await userEvent.click(button)
    expect(await screen.findByRole('dialog', { name: 'Settings of Uptime' }, { timeout: 5000 })).toBeInTheDocument()
    expect(button).toHaveAttribute('aria-expanded', 'true')
    await userEvent.click(button)
    expect(screen.queryByRole('dialog', { name: 'Settings of Uptime' })).not.toBeInTheDocument()
    await userEvent.click(button)
    const settings = await screen.findByRole('dialog', { name: 'Settings of Uptime' })
    await waitFor(() => expect(settings).toHaveFocus())
    await userEvent.keyboard('{Escape}')
    expect(screen.queryByRole('dialog', { name: 'Settings of Uptime' })).not.toBeInTheDocument()
    expect(button).toHaveFocus()
  })

  it('ask before one is taken from the unit, from its settings', async () => {
    open('app', { unitPanels: [own] })
    await userEvent.click((await row('Uptime')).getByRole('button', { name: 'Settings of Uptime' }))
    await userEvent.click(within(await screen.findByRole('dialog', { name: 'Settings of Uptime' }, { timeout: 5000 })).getByRole('button', { name: 'Remove from the unit' }))
    expect(await screen.findByRole('alertdialog', { name: 'Detach Uptime from App?' }, { timeout: 5000 })).toBeInTheDocument()
    expect(screen.queryByRole('dialog', { name: 'Settings of Uptime' })).not.toBeInTheDocument()
  })

  it('stand under the targets, and before them when a rule is not kept', async () => {
    const order = () => [...document.querySelectorAll('.unit-goal > section')].map((part) => part.getAttribute('aria-label'))
    open('app', { unitPanels: withState({ rules: [] }) })
    await row('Uptime')
    expect(order()).toEqual(['Targets', 'Plugins'])
    cleanup()
    open('app', { chart: 'goals', unitPanels: withState({ rules: [{ ...own?.rules[0], state: 'broken' }] }) })
    await row('Uptime')
    await waitFor(() => expect(order()).toEqual(['Plugins', 'Targets']))
  })

  it('offer no add where no plugin can be attached', async () => {
    open('app', { unitPanels: [own] })
    await row('Uptime')
    expect(screen.queryByRole('button', { name: 'Add a plugin' })).not.toBeInTheDocument()
  })

  for (const panels of [[own], []]) {
    it(`say that the plugins that can be added could not be read because a file was lost, and read them again at a press (${panels.length} attached)`, async () => {
      const node = createTestNode({ chart: 'sample', now: new Date('2026-11-24T12:00:00Z'), plugins: 'sample', unitPanels: panels })
      let isLost = true
      const client = createApiClient((request) => (isLost && new URL(request.url).pathname === '/api/plugins' ? Promise.reject(new FilesLostError()) : node.handle(request)))
      renderApp({ path: '/org/acme/app?tab=goal', node, client, enrolled: true })
      const plugins = within(await screen.findByRole('region', { name: 'Plugins' }))
      const notice = within(await plugins.findByRole('alert', undefined, { timeout: 5000 }))
      expect(notice.getByText('This part could not be loaded.')).toBeInTheDocument()
      expect(plugins.queryAllByRole('listitem', { name: 'Uptime' })).toHaveLength(panels.length)
      isLost = false
      await userEvent.click(notice.getByRole('button', { name: 'Load again' }))
      await waitFor(() => expect(screen.queryByText('This part could not be loaded.')).not.toBeInTheDocument())
      expect(screen.queryByRole('alert')).not.toBeInTheDocument()
    })
  }

  it('say it in Japanese', async () => {
    open('app', { unitPanels: [own] }, 'ja')
    const uptime = await row('Uptime')
    expect(uptime.getByText('Whether an address answers, and how fast（1時間ごと）')).toBeInTheDocument()
    expect(uptime.getByRole('button', { name: 'Uptimeの設定' })).toBeInTheDocument()
    expect(screen.getByText('目標にする数字を、自動で読みます。')).toBeInTheDocument()
  })

  it('are not drawn by a node that does not list the capability', async () => {
    open('app', { plugins: undefined })
    expect(await screen.findByRole('heading', { name: 'This unit has no targets yet' }, { timeout: 5000 })).toBeInTheDocument()
    expect(screen.queryByRole('region', { name: 'Plugins' })).not.toBeInTheDocument()
  })

  it('are not drawn for a unit that has none', async () => {
    open('app', { unitPanels: [] })
    expect(await screen.findByRole('heading', { name: 'This unit has no targets yet' }, { timeout: 5000 })).toBeInTheDocument()
    expect(screen.queryByRole('region', { name: 'Plugins' })).not.toBeInTheDocument()
  })
})
