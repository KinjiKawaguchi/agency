import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act, render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import sample from '../../../../testdata/plugins.sample.json' with { type: 'json' }
import type { Panel } from '../../api/calls/unitPlugins'
import { createApiClient } from '../../api/client'
import { ApiProvider } from '../../api/context'
import { readUnitPlugins } from '../../api/unitPluginsAnswers'
import { I18nProvider } from '../../i18n'
import { PluginSettingsSheet } from './PluginSettingsSheet'
import { draftOf } from './settingsDraft'

// The save of the settings sheet on its own: what it reads before it writes, what it writes, and what it says of a write whose answer did not come. The tab's tests have the button.

const [own] = readUnitPlugins({ org: 'acme', unit: 'app', panels: sample.unit.panels }).panels as [Panel]

interface Node {
  /** The panels the unit answers with, now: a test changes them between the opening and the save. */
  panels: unknown[]
  /** How a write is answered. */
  put: (body: unknown) => Response | Promise<Response>
  /** A read of the unit's panels that fails with this status. */
  readFails?: number
}

function setup(node: Node, locale: 'en' | 'ja' = 'en', held: Panel = own) {
  const reads: string[] = []
  const writes: { path: string; body: unknown }[] = []
  const closed = vi.fn()
  const client = createApiClient(async (request) => {
    const path = new URL(request.url).pathname
    if (request.method === 'PUT') {
      const body: unknown = await request.json()
      writes.push({ path, body })
      return node.put(body)
    }
    reads.push(path)
    if (node.readFails !== undefined) return Response.json({ error: 'No.' }, { status: node.readFails })
    return Response.json({ org: 'acme', unit: 'app', panels: node.panels })
  })
  const queries = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  const invalidated = vi.spyOn(queries, 'invalidateQueries')
  const draft = draftOf(held, 'app')
  if (draft === undefined) throw new Error('no draft')
  render(
    <I18nProvider initial={locale}>
      <ApiProvider client={client}>
        <QueryClientProvider client={queries}>
          <PluginSettingsSheet org="acme" unit="app" opened={held} draft={draft} onClose={closed} />
        </QueryClientProvider>
      </ApiProvider>
    </I18nProvider>,
  )
  return { reads, writes, closed, invalidated }
}

const answered = () => Response.json({ org: 'acme', unit: 'app', plugin: 'uptime', settings: {}, limits: [], onBroken: [], everySeconds: 86400 })
const flush = () => act(async () => { await new Promise((resolve) => setTimeout(resolve, 40)) })
const save = async () => { await userEvent.click(screen.getByRole('button', { name: 'Save' })); await flush() }

beforeAll(() => {
  Object.defineProperty(HTMLDialogElement.prototype, 'showModal', { configurable: true, value: function (this: HTMLDialogElement) { this.setAttribute('open', '') } })
  Object.defineProperty(HTMLDialogElement.prototype, 'close', { configurable: true, value: function (this: HTMLDialogElement) { this.removeAttribute('open') } })
})
afterAll(() => {
  Reflect.deleteProperty(HTMLDialogElement.prototype, 'showModal')
  Reflect.deleteProperty(HTMLDialogElement.prototype, 'close')
})

describe('the settings sheet of a plugin on a unit', () => {
  it('opens on what the panel holds: its interval and whether it marks the unit', () => {
    setup({ panels: sample.unit.panels, put: answered })
    expect(screen.getByRole('combobox', { name: 'How often it is read' })).toHaveValue('3600')
    expect(screen.getByRole('checkbox', { name: 'Mark the unit in the org tree' })).toBeChecked()
  })

  it('reads the panels again before it writes, writes the attachment with only the two changed, and closes', async () => {
    const { reads, writes, closed, invalidated } = setup({ panels: sample.unit.panels, put: answered })
    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'How often it is read' }), '86400')
    await userEvent.click(screen.getByRole('checkbox', { name: 'Mark the unit in the org tree' }))
    await save()
    expect(reads).toEqual(['/api/orgs/acme/units/app/plugins'])
    expect(writes).toEqual([{ path: '/api/orgs/acme/units/app/plugins/uptime', body: { settings: own.settings, limits: [], onBroken: [], everySeconds: 86400 } }])
    expect(closed).toHaveBeenCalledOnce()
    expect(invalidated).toHaveBeenCalledWith({ queryKey: ['unitPlugins', 'acme'] })
  })

  it('sends back what the attachment holds besides the two it changes: the owner’s limits, the settings, and the words of onBroken it does not change', async () => {
    const rich = { ...own, onBroken: ['mark', 'notify'], limits: [{ rule: 'slow', limit: '3' }], settings: { url: 'https://status.example.com', tags: ['a', 'b'] } } as Panel
    const served = sample.unit.panels.map((panel, index) => (index === 0 ? { ...panel, ...rich } : panel))
    const { writes } = setup({ panels: served, put: answered }, 'en', rich)
    await userEvent.click(screen.getByRole('checkbox', { name: 'Mark the unit in the org tree' }))
    await save()
    expect(writes).toEqual([{ path: '/api/orgs/acme/units/app/plugins/uptime', body: { settings: { url: 'https://status.example.com', tags: ['a', 'b'] }, limits: [{ rule: 'slow', limit: '3' }], onBroken: ['notify'], everySeconds: 3600 } }])
  })

  it('finds the plugin’s attachment to this unit even when the one of a unit above is listed first', async () => {
    const [mine, above] = sample.unit.panels
    const { writes, closed } = setup({ panels: [above, mine], put: answered })
    await save()
    expect(writes).toHaveLength(1)
    expect(closed).toHaveBeenCalledOnce()
  })

  it('writes nothing when the attachment was changed elsewhere since the sheet was opened, and says to open it again', async () => {
    const elsewhere = sample.unit.panels.map((panel, index) => (index === 0 ? { ...panel, limits: [{ rule: 'slow', limit: '3' }] } : panel))
    const { writes, closed } = setup({ panels: elsewhere, put: answered })
    await save()
    expect(writes).toEqual([])
    expect(closed).not.toHaveBeenCalled()
    expect(screen.getByRole('alert')).toHaveTextContent('It was changed somewhere else, so please open it again.')
  })

  it('writes nothing when the plugin is no longer attached to the unit', async () => {
    const { writes } = setup({ panels: [sample.unit.panels[1]], put: answered })
    await save()
    expect(writes).toEqual([])
    expect(screen.getByRole('alert')).toHaveTextContent('It was changed somewhere else')
  })

  it('writes nothing when the panels cannot be read just now, and says so', async () => {
    const { writes, closed } = setup({ panels: sample.unit.panels, put: answered, readFails: 503 })
    await save()
    expect(writes).toEqual([])
    expect(closed).not.toHaveBeenCalled()
    expect(screen.getByRole('alert')).toHaveTextContent('The plugins of this unit cannot be read just now.')
  })

  it('says that it is not known whether a write took effect when no answer came, keeps the sheet open, and reads the panels again', async () => {
    const { closed, invalidated } = setup({ panels: sample.unit.panels, put: () => { throw new TypeError('Failed to fetch') } })
    await save()
    expect(screen.getByRole('alert')).toHaveTextContent('It is not known whether this took effect.')
    expect(closed).not.toHaveBeenCalled()
    expect(invalidated).toHaveBeenCalledWith({ queryKey: ['unitPlugins', 'acme'] })
  })

  it('says a refusal as a refusal, and not as one whose answer was lost', async () => {
    const { closed } = setup({ panels: sample.unit.panels, put: () => Response.json({ error: 'No such interval.' }, { status: 400 }) })
    await save()
    expect(screen.getByRole('alert')).toHaveTextContent('The settings were not saved.')
    expect(screen.queryByText('It is not known whether this took effect.')).not.toBeInTheDocument()
    expect(closed).not.toHaveBeenCalled()
  })

  it('does not ask twice while a save is going: its buttons wait', async () => {
    let release: () => void = () => undefined
    const held = new Promise<void>((resolve) => { release = resolve })
    const { writes } = setup({ panels: sample.unit.panels, put: async () => { await held; return answered() } })
    await userEvent.click(screen.getByRole('button', { name: 'Save' }))
    await flush()
    expect(screen.getByRole('button', { name: 'Save' })).toBeDisabled()
    expect(screen.getByRole('button', { name: 'Cancel' })).toBeDisabled()
    expect(screen.getByRole('combobox')).toBeDisabled()
    release()
    await flush()
    expect(writes).toHaveLength(1)
  })

  it('says it in Japanese', async () => {
    setup({ panels: sample.unit.panels, put: answered }, 'ja')
    expect(screen.getByRole('combobox', { name: '読む間隔' })).toHaveDisplayValue('1 時間ごと')
    expect(screen.getByRole('checkbox', { name: '組織の木で、単位に印を付ける' })).toBeChecked()
    expect(screen.getByRole('button', { name: '保存' })).toBeInTheDocument()
  })
})
