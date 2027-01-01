import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { render, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import about from '../../../../../../testdata/about.sample.json' with { type: 'json' }
import sample from '../../../../../../testdata/plugins.sample.json' with { type: 'json' }
import type { PluginSpec } from '@/api/calls/unitPlugins'
import { createApiClient } from '@/api/client'
import { ApiProvider } from '@/api/context'
import { readPluginSpecs } from '@/api/pluginSpecsAnswers'
import { I18nProvider } from '@/i18n'
import { AddPluginSheet } from './AddPluginSheet'
import { attachableSpecs, isAttachedTo } from './attachable'
import type { OrgChart } from '@/api/clientApi'
import { DetachQuestion } from './DetachQuestion'

// The two writes of a unit's plugins on their own: what the add sheet lists and sends, and what the question before a plugin is taken away says and sends. The page's tests (PluginsPart.test.tsx) have them in their place.

const specs = (...entries: unknown[]): PluginSpec[] => readPluginSpecs({ plugins: entries })
const entry = (id: string, changes: Record<string, unknown> = {}) => ({ id, label: id.toUpperCase(), reads: `Reads ${id}`, provider: 'node', isOn: true, keys: [], settings: [], rules: [], attachedTo: [], ...changes })

interface Shown {
  status?: number
  locale?: 'en' | 'ja'
}

function wrap(client: ReturnType<typeof createApiClient>, locale: 'en' | 'ja', children: React.ReactNode) {
  const queries = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  return render(<I18nProvider initial={locale}><ApiProvider client={client}><QueryClientProvider client={queries}>{children}</QueryClientProvider></ApiProvider></I18nProvider>)
}

function node(status: number | undefined) {
  const writes: { method: string; path: string; body: unknown }[] = []
  const client = createApiClient(async (request) => {
    writes.push({ method: request.method, path: new URL(request.url).pathname, body: await request.json().catch(() => undefined) })
    if (status !== undefined) return Response.json({ error: 'No.' }, { status })
    return request.method === 'DELETE' ? new Response(null, { status: 204 }) : Response.json({ org: 'acme', unit: 'app', plugin: 'a', settings: {}, limits: [], onBroken: [], everySeconds: 3600 })
  })
  return { writes, client }
}

beforeAll(() => {
  Object.defineProperty(HTMLDialogElement.prototype, 'showModal', { configurable: true, value: function (this: HTMLDialogElement) { this.setAttribute('open', '') } })
  Object.defineProperty(HTMLDialogElement.prototype, 'close', { configurable: true, value: function (this: HTMLDialogElement) { this.removeAttribute('open') } })
})
afterAll(() => {
  Reflect.deleteProperty(HTMLDialogElement.prototype, 'showModal')
  Reflect.deleteProperty(HTMLDialogElement.prototype, 'close')
})

describe('the plugins the add sheet lists', () => {
  it('are those that are on and need no setting typed: none, or every one with a default', () => {
    const listed = attachableSpecs(specs(
      entry('plain'),
      entry('off', { isOn: false }),
      entry('typed', { settings: [{ name: 'url', label: 'Address', kind: 'url' }] }),
      entry('defaulted', { settings: [{ name: 'every', label: 'Every', kind: 'integer', default: 5 }] }),
      entry('mixed', { settings: [{ name: 'every', label: 'Every', kind: 'integer', default: 5 }, { name: 'url', label: 'Address', kind: 'url' }] }),
    ))
    expect(listed.map((plugin) => plugin.id)).toEqual(['plain', 'defaulted'])
  })

  it('know that one is attached to the unit, and not that it is attached to another', () => {
    const [plugin] = specs(entry('a', { attachedTo: [{ org: 'acme', unit: 'app' }] }))
    expect(isAttachedTo(plugin as PluginSpec, 'acme', 'app')).toBe(true)
    expect(isAttachedTo(plugin as PluginSpec, 'acme', 'web')).toBe(false)
    expect(isAttachedTo(plugin as PluginSpec, 'other', 'app')).toBe(false)
  })

  it('are read from the node’s sample, which has one on and one off', () => {
    expect(readPluginSpecs(sample.list).map((plugin) => [plugin.id, plugin.isOn])).toEqual(sample.list.plugins.map((plugin) => [plugin.id, plugin.isOn]))
  })
})

describe('the add sheet', () => {
  const open = ({ status, locale = 'en' }: Shown = {}, plugins = specs(entry('a'), entry('b', { attachedTo: [{ org: 'acme', unit: 'app' }] }))) => {
    const { writes, client } = node(status)
    const onClose = vi.fn()
    wrap(client, locale, <AddPluginSheet org="acme" unit="app" unitLabel="App" plugins={plugins} onClose={onClose} />)
    return { writes, onClose, user: userEvent.setup() }
  }

  it('is a dialog that says where the plugin goes and lists what can be chosen, with an attached one that cannot', () => {
    open()
    const dialog = within(screen.getByRole('dialog', { name: 'Add a plugin' }))
    expect(dialog.getByText('It is attached to App. It shows on the units below too.')).toBeInTheDocument()
    expect(dialog.getByRole('radio', { name: /^A\b/ })).not.toHaveAttribute('aria-disabled', 'true')
    expect(dialog.getByRole('radio', { name: /B \(attached\)/ })).toHaveAttribute('aria-disabled', 'true')
  })

  it('says that a plugin the node does not have yet is added on the node’s machine, and that deciding an agent’s request does not add it', () => {
    open()
    const dialog = within(screen.getByRole('dialog', { name: 'Add a plugin' }))
    expect(dialog.getByText(/^A plugin this node does not have yet cannot be added here\. It is added on the node’s machine: its entry goes into “plugins” in config\.json/)).toBeInTheDocument()
    expect(dialog.getByText(/A plugin an agent writes comes as a request, and deciding it does not add it\.$/)).toBeInTheDocument()
  })

  it('sends nothing until one is chosen, then attaches that plugin with the plugin’s own defaults, and closes', async () => {
    const { writes, onClose, user } = open()
    expect(screen.getByRole('button', { name: 'Add' })).toBeDisabled()
    await user.click(screen.getByRole('radio', { name: /^A\b/ }))
    await user.click(screen.getByRole('button', { name: 'Add' }))
    await waitFor(() => expect(onClose).toHaveBeenCalled())
    expect(writes).toEqual([{ method: 'PUT', path: '/api/orgs/acme/units/app/plugins/a', body: {} }])
  })

  it('stays open and says it was not added when the node refuses, and sends once', async () => {
    const { writes, onClose, user } = open({ status: 400 })
    await user.click(screen.getByRole('radio', { name: /^A\b/ }))
    await user.click(screen.getByRole('button', { name: 'Add' }))
    expect(await screen.findByRole('alert')).toHaveTextContent('The plugin was not added.')
    expect(onClose).not.toHaveBeenCalled()
    expect(writes).toHaveLength(1)
  })

  it('closes without a write when it is cancelled', async () => {
    const { writes, onClose, user } = open()
    await user.click(screen.getByRole('button', { name: 'Cancel' }))
    expect(onClose).toHaveBeenCalled()
    expect(writes).toEqual([])
  })

  it('says it in Japanese', () => {
    open({ locale: 'ja' })
    expect(screen.getByRole('dialog', { name: 'プラグインを追加' })).toBeInTheDocument()
    expect(screen.getByText('App に付けます。下のチームにも出ます。')).toBeInTheDocument()
    expect(screen.getByRole('radio', { name: /B（付いています）/ })).toHaveAttribute('aria-disabled', 'true')
    expect(screen.getByRole('button', { name: '追加' })).toBeInTheDocument()
    expect(screen.getByText('このノードにまだないプラグインは、ここでは追加できません。ノードのマシンで config.json の「plugins」に追加し、ノードを起動し直すと、組織の「プラグイン」ページに出ます。エージェントが書いたプラグインはリクエストで届きますが、決めても追加されません。')).toBeInTheDocument()
  })
})

describe('the question before a plugin is taken from a unit', () => {
  const chart = { units: [{ id: 'app', label: 'App' }], kpis: [{ id: 'lead-time', label: 'Lead time' }] } as unknown as OrgChart
  const SOURCES = [{ kpi: 'lead-time', unit: 'app', plugin: 'a', output: 'x' }, { kpi: 'other', unit: 'web', plugin: 'a', output: 'x' }, { kpi: 'signups', unit: 'app', plugin: 'b', output: 'x' }]
  const show = ({ status, locale = 'en', links = true, sources = SOURCES }: Shown & { links?: boolean; sources?: unknown } = {}) => {
    const writes: { method: string; path: string }[] = []
    const client = createApiClient(async (request) => {
      const { pathname } = new URL(request.url)
      if (pathname === '/api/about') return Response.json({ ...about, capabilities: links ? ['kpiSources'] : [] })
      if (pathname.endsWith('/kpi-sources')) return sources === 'unread' ? Response.json({ error: 'No.' }, { status: 500 }) : Response.json({ sources })
      writes.push({ method: request.method, path: pathname })
      return status === undefined ? new Response(null, { status: 204 }) : Response.json({ error: 'No.' }, { status })
    })
    const onClose = vi.fn()
    wrap(client, locale, <DetachQuestion org="acme" unit="app" plugin="a" label="Uptime" chart={chart} isOpen onClose={onClose} />)
    return { writes, onClose, user: userEvent.setup() }
  }

  it('names the plugin and the unit, and the numbers that stop: those this attachment gives, and no others', async () => {
    show()
    const dialog = within(await screen.findByRole('alertdialog', { name: 'Detach Uptime from App?' }))
    expect(await dialog.findByText('Its settings here are lost. No new numbers come in for Lead time.')).toBeInTheDocument()
  })

  it('says no more than that the settings go where it gives no number, or the node links none', async () => {
    show({ links: false })
    await waitFor(() => expect(screen.getByRole('button', { name: 'Detach' })).toBeEnabled())
    expect(screen.getByText('Its settings here are lost.')).toBeInTheDocument()
  })

  it('says that it could not be read which numbers stop, and can still be answered', async () => {
    show({ sources: 'unread' })
    expect(await screen.findByText('Its settings here are lost. Which numbers stop could not be read.')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Detach' })).toBeEnabled()
  })

  it('detaches the plugin from the unit and closes', async () => {
    const { writes, onClose, user } = show()
    await waitFor(() => expect(screen.getByRole('button', { name: 'Detach' })).toBeEnabled())
    await user.click(screen.getByRole('button', { name: 'Detach' }))
    await waitFor(() => expect(onClose).toHaveBeenCalled())
    expect(writes).toEqual([{ method: 'DELETE', path: '/api/orgs/acme/units/app/plugins/a' }])
  })

  it('stays and says it was not detached when the node refuses', async () => {
    const { onClose, user } = show({ status: 500 })
    await waitFor(() => expect(screen.getByRole('button', { name: 'Detach' })).toBeEnabled())
    await user.click(screen.getByRole('button', { name: 'Detach' }))
    expect(await screen.findByRole('alert')).toHaveTextContent('The plugin was not detached.')
    expect(onClose).not.toHaveBeenCalled()
  })

  it('is asked in Japanese as the sample asks it', async () => {
    show({ locale: 'ja' })
    expect(await screen.findByRole('alertdialog', { name: 'Appから「Uptime」を外しますか？' })).toBeInTheDocument()
    expect(await screen.findByText('この設定は消えます。「Lead time」には、数字が入らなくなります。')).toBeInTheDocument()
  })
})
