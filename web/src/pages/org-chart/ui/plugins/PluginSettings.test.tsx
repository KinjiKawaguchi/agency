import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act, render, screen, waitFor, within } from '@testing-library/react'
import { useRef, useState } from 'react'
import userEvent from '@testing-library/user-event'
import sample from '../../../../../../testdata/plugins.sample.json' with { type: 'json' }
import type { Panel } from '@/api/calls/unitPlugins'
import { createApiClient } from '@/api/client'
import { ApiProvider } from '@/api/context'
import { readUnitPlugins } from '@/api/unitPluginsAnswers'
import { I18nProvider } from '@/i18n'
import { PluginSettings } from './PluginSettings'
import { draftOf } from './settingsDraft'

// The save of the settings on their own: what it reads before it writes, what it writes, and what it says of a write whose answer did not come. The tab's tests have the button.

const [own] = readUnitPlugins({ org: 'acme', unit: 'app', panels: sample.unit.panels }).panels as [Panel]

interface Node {
  /** The panels the unit answers with, now: a test changes them between the opening and the save. */
  panels: unknown[]
  /** How a write is answered. */
  put: (body: unknown) => Response | Promise<Response>
  /** A read of the unit's panels that fails with this status. */
  readFails?: number
}

/** The settings as the row of the plugin holds them. */
function Shown({ held, onClose, onRemove }: { held: Panel; onClose: () => void; onRemove: () => void }) {
  const button = useRef<HTMLButtonElement>(null)
  const [isSending, setSending] = useState(false)
  const draft = draftOf(held, 'app')
  if (draft === undefined) throw new Error('no draft')
  return (
    <>
      <button ref={button} type="button">The button</button>
      <PluginSettings org="acme" unit="app" opened={held} draft={draft} button={button} isSending={isSending} onSending={setSending} onClose={onClose} onRemove={onRemove} />
    </>
  )
}

function setup(node: Node, locale: 'en' | 'ja' = 'en', held: Panel = own) {
  const reads: string[] = []
  const writes: { path: string; body: unknown }[] = []
  const closed = vi.fn()
  const removed = vi.fn()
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
  render(
    <I18nProvider initial={locale}>
      <ApiProvider client={client}>
        <QueryClientProvider client={queries}>
          <Shown held={held} onClose={closed} onRemove={removed} />
        </QueryClientProvider>
      </ApiProvider>
    </I18nProvider>,
  )
  return { reads, writes, closed, removed, invalidated }
}

const answered = () => Response.json({ org: 'acme', unit: 'app', plugin: 'uptime', settings: {}, limits: [], onBroken: [], everySeconds: 86400 })
const flush = () => act(async () => { await new Promise((resolve) => setTimeout(resolve, 40)) })
const save = async () => { await userEvent.click(screen.getByRole('button', { name: 'Save' })); await flush() }

/** Something is changed, so that there is something to save. */
const changeMark = () => userEvent.click(screen.getByRole('switch', { name: 'Mark the unit in the org tree' }))

describe('the settings of a plugin on a unit', () => {
  it('open on what the panel holds: its interval, its limits and whether it marks the unit, with nothing to save yet', () => {
    setup({ panels: sample.unit.panels, put: answered }, 'en', { ...own, limits: [{ rule: 'slow', limit: '3' }] })
    expect(screen.getByRole('button', { name: 'every hour' })).toHaveAttribute('aria-pressed', 'true')
    expect(screen.getByRole('textbox', { name: 'Answers within' })).toHaveValue('3')
    expect(screen.getByRole('switch', { name: 'Mark the unit in the org tree' })).toBeChecked()
    expect(screen.getByRole('button', { name: 'Save' })).toBeDisabled()
  })

  it('show the rule’s own limit in an empty field while the owner has set none', () => {
    setup({ panels: sample.unit.panels, put: answered })
    expect(screen.getByRole('textbox', { name: 'Answers within' })).toHaveValue('')
    expect(screen.getByRole('textbox', { name: 'Answers within' })).toHaveAttribute('placeholder', '2')
    expect(screen.getByText('s or less')).toBeInTheDocument()
  })

  it('turn the mark by a press on its words too', async () => {
    setup({ panels: sample.unit.panels, put: answered })
    await userEvent.click(screen.getByText('Mark the unit in the org tree'))
    expect(screen.getByRole('switch')).not.toBeChecked()
    expect(screen.getByRole('button', { name: 'Save' })).toBeEnabled()
  })

  it('have no mark to set for a plugin with no rule', () => {
    setup({ panels: sample.unit.panels, put: answered }, 'en', { ...own, rules: [] })
    expect(screen.queryByRole('switch')).not.toBeInTheDocument()
  })

  it('read the panels again before they write, write the attachment with only what was changed, and close once it is seen that it is saved', async () => {
    const { reads, writes, closed, invalidated } = setup({ panels: sample.unit.panels, put: answered })
    await userEvent.click(screen.getByRole('button', { name: 'every day' }))
    await changeMark()
    await save()
    expect(reads).toEqual(['/api/orgs/acme/units/app/plugins'])
    expect(writes).toEqual([{ path: '/api/orgs/acme/units/app/plugins/uptime', body: { settings: own.settings, limits: [], onBroken: [], everySeconds: 86400 } }])
    expect(invalidated).toHaveBeenCalledWith({ queryKey: ['unitPlugins', 'acme'] })
    expect(closed).not.toHaveBeenCalled()
    await waitFor(() => expect(closed).toHaveBeenCalledOnce(), { timeout: 3000 })
  })

  it('send a limit that was typed, a span as its seconds', async () => {
    const { writes } = setup({ panels: sample.unit.panels, put: answered })
    await userEvent.type(screen.getByRole('textbox', { name: 'Answers within' }), '3m')
    await save()
    expect(writes).toEqual([{ path: '/api/orgs/acme/units/app/plugins/uptime', body: { settings: own.settings, limits: [{ rule: 'slow', limit: '180' }], onBroken: ['mark'], everySeconds: 3600 } }])
  })

  it('send nothing while a field holds what is no limit, and say how it is written', async () => {
    const { writes } = setup({ panels: sample.unit.panels, put: answered })
    await userEvent.type(screen.getByRole('textbox', { name: 'Answers within' }), 'soon')
    expect(screen.getByRole('alert')).toHaveTextContent('Write 7d, 1.5h, 30m, or a number of seconds.')
    expect(screen.getByRole('button', { name: 'Save' })).toBeDisabled()
    await userEvent.type(screen.getByRole('textbox', { name: 'Answers within' }), '{Enter}')
    await flush()
    expect(writes).toEqual([])
  })

  it('send back what the attachment holds besides what was changed: the owner’s limits, the settings, and the words of onBroken that are not the mark', async () => {
    const rich = { ...own, onBroken: ['mark', 'notify'], limits: [{ rule: 'slow', limit: '3' }], settings: { url: 'https://status.example.com', tags: ['a', 'b'] } } as Panel
    const served = sample.unit.panels.map((panel, index) => (index === 0 ? { ...panel, ...rich } : panel))
    const { writes } = setup({ panels: served, put: answered }, 'en', rich)
    await changeMark()
    await save()
    expect(writes).toEqual([{ path: '/api/orgs/acme/units/app/plugins/uptime', body: { settings: { url: 'https://status.example.com', tags: ['a', 'b'] }, limits: [{ rule: 'slow', limit: '3' }], onBroken: ['notify'], everySeconds: 3600 } }])
  })

  it('find the plugin’s attachment to this unit even when the one of a unit above is listed first', async () => {
    const [mine, above] = sample.unit.panels
    const { writes } = setup({ panels: [above, mine], put: answered })
    await changeMark()
    await save()
    expect(writes).toHaveLength(1)
  })

  it('write nothing when the attachment was changed elsewhere since the settings were opened, and say to open it again', async () => {
    const elsewhere = sample.unit.panels.map((panel, index) => (index === 0 ? { ...panel, limits: [{ rule: 'slow', limit: '3' }] } : panel))
    const { writes, closed } = setup({ panels: elsewhere, put: answered })
    await changeMark()
    await save()
    expect(writes).toEqual([])
    expect(closed).not.toHaveBeenCalled()
    expect(screen.getByRole('alert')).toHaveTextContent('It was changed somewhere else, so please open it again.')
    // The same would be answered again: there is nothing to press but the way out.
    expect(screen.getByRole('button', { name: 'Save again' })).toBeDisabled()
  })

  it('write nothing when the plugin is no longer attached to the unit', async () => {
    const { writes } = setup({ panels: [sample.unit.panels[1]], put: answered })
    await changeMark()
    await save()
    expect(writes).toEqual([])
    expect(screen.getByRole('alert')).toHaveTextContent('It was changed somewhere else')
  })

  it('write nothing when the panels cannot be read just now, and say so', async () => {
    const { writes, closed } = setup({ panels: sample.unit.panels, put: answered, readFails: 503 })
    await changeMark()
    await save()
    expect(writes).toEqual([])
    expect(closed).not.toHaveBeenCalled()
    expect(screen.getByRole('alert')).toHaveTextContent('The plugins of this unit cannot be read just now.')
  })

  it('say that it is not known whether a write took effect when no answer came, stay open, and read the panels again', async () => {
    const { closed, invalidated } = setup({ panels: sample.unit.panels, put: () => { throw new TypeError('Failed to fetch') } })
    await changeMark()
    await save()
    expect(screen.getByRole('alert')).toHaveTextContent('It is not known whether this took effect.')
    expect(closed).not.toHaveBeenCalled()
    expect(invalidated).toHaveBeenCalledWith({ queryKey: ['unitPlugins', 'acme'] })
  })

  it('say a refusal as a refusal, and not as one whose answer was lost', async () => {
    const { closed } = setup({ panels: sample.unit.panels, put: () => Response.json({ error: 'No such interval.' }, { status: 400 }) })
    await changeMark()
    await save()
    expect(screen.getByRole('alert')).toHaveTextContent('The settings were not saved.')
    expect(screen.queryByText('It is not known whether this took effect.')).not.toBeInTheDocument()
    expect(closed).not.toHaveBeenCalled()
  })

  it('do not ask twice while a save is going: everything waits', async () => {
    let release: () => void = () => undefined
    const held = new Promise<void>((resolve) => { release = resolve })
    const { writes, closed } = setup({ panels: sample.unit.panels, put: async () => { await held; return answered() } })
    await changeMark()
    await userEvent.click(screen.getByRole('button', { name: 'Save' }))
    await userEvent.keyboard('{Enter}')
    await flush()
    expect(screen.getByRole('button', { name: 'Remove from the unit' })).toBeDisabled()
    expect(screen.getByRole('switch')).toHaveAttribute('aria-readonly', 'true')
    // It cannot be left either, as its answer has to be seen.
    await userEvent.keyboard('{Escape}')
    expect(closed).not.toHaveBeenCalled()
    release()
    await flush()
    expect(writes).toHaveLength(1)
  })

  it('say it in Japanese', async () => {
    setup({ panels: sample.unit.panels, put: answered }, 'ja')
    const intervals = within(screen.getByRole('group', { name: '読む間隔' }))
    expect(intervals.getByRole('button', { name: '1時間ごと' })).toHaveAttribute('aria-pressed', 'true')
    expect(intervals.getByRole('button', { name: '1日ごと' })).toBeInTheDocument()
    expect(screen.getByText('秒以下')).toBeInTheDocument()
    expect(screen.getByRole('switch', { name: '組織図でチームに印を付ける' })).toBeChecked()
    expect(screen.getByRole('button', { name: '保存' })).toBeInTheDocument()
  })

  it('hold the way to take the plugin from the unit, which only asks', async () => {
    const { writes, removed } = setup({ panels: sample.unit.panels, put: answered })
    await userEvent.click(screen.getByRole('button', { name: 'Remove from the unit' }))
    expect(removed).toHaveBeenCalledOnce()
    expect(writes).toEqual([])
  })
})
