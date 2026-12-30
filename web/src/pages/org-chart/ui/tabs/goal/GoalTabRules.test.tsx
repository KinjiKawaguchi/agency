import { cleanup, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import sample from '../../../../../../../testdata/plugins.sample.json' with { type: 'json' }
import { createApiClient } from '@/api/client'
import { partInfo } from '@/shared/partInfo'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'

const NOW = new Date('2026-11-24T12:00:00Z')
// What stands behind the ⓘ of a heading is here from the first draw.
beforeAll(() => partInfo.load())

beforeEach(() => {
  Object.defineProperty(HTMLDialogElement.prototype, 'showModal', { configurable: true, value: function (this: HTMLDialogElement) { this.setAttribute('open', '') } })
  Object.defineProperty(HTMLDialogElement.prototype, 'close', { configurable: true, value: function (this: HTMLDialogElement) { this.removeAttribute('open') } })
})
afterEach(() => {
  cleanup()
  Reflect.deleteProperty(HTMLDialogElement.prototype, 'showModal')
  Reflect.deleteProperty(HTMLDialogElement.prototype, 'close')
})

const SCOPE = 'This unit’s goal is not to raise a number but to keep the rules of its plugins.'
const open = (options: Parameters<typeof createTestNode>[0] = {}) => {
  // The sample chart lists no KPI, so a unit has no target and what it keeps to is the rules of its plugins.
  const node = createTestNode({ chart: 'sample', now: NOW, plugins: 'sample', unitPanels: 'sample', ...options })
  return renderApp({ path: '/org/acme/app?tab=goal', node, client: createApiClient((request) => node.handle(request)), enrolled: true })
}
const plugins = async () => within(await screen.findByRole('region', { name: 'Plugins' }, { timeout: 5000 }))

describe('the rules of a unit’s plugins on its 目標 tab', () => {
  it('are what a unit with a plugin and no KPI aims at, which the ⓘ of the plugins says, and the tab is not an empty one', async () => {
    open()
    expect((await plugins()).getByText(SCOPE)).toBeInTheDocument()
    expect(screen.queryByText('This unit has no targets yet')).not.toBeInTheDocument()
  })

  it('are not said to be its goal where it has targets', async () => {
    open({ chart: 'goals' })
    expect((await plugins()).queryByText(SCOPE)).not.toBeInTheDocument()
  })

  it('say on the row of the plugin which one is not kept, with the figures the node gave, before anything is opened', async () => {
    open()
    const section = await plugins()
    const line = within(section.getByText('Answers within').closest('.unit-plugin-broken') as HTMLElement)
    expect(line.getByText(/Now 2\.4 s/)).toBeInTheDocument()
    expect(line.getByText(/Limit 2 s/)).toBeInTheDocument()
  })

  it('marks the Goals tab when a rule is broken and chart marking is off', async () => {
    open({ orgAttachments: [{ unit: 'app', plugin: 'uptime', state: 'ok', broken: 1, unknown: 0, marked: false }] })
    const goal = await screen.findByRole('link', { name: /^Targets/ })
    expect(await within(goal).findByRole('img', { name: 'A rule is not kept' })).toBeInTheDocument()
  })

  it('offers only the catalog cards for adding a plugin in the empty unit', async () => {
    open({ unitPanels: [], plugins: [{ id: 'uptime', label: 'Uptime', reads: 'Reads response time.', isOn: true, attachedTo: [], settings: [], rules: [], outputs: [{ id: 'delay', label: 'Response time', unit: 'seconds' }] }] })
    const catalog = within(await screen.findByRole('region', { name: 'Add a plugin' }, { timeout: 5000 }))
    expect(catalog.getByRole('heading', { name: 'Add a plugin' })).toBeInTheDocument()
    expect(catalog.getByText('Response time', { exact: true })).toBeInTheDocument()
    expect(screen.queryByRole('heading', { name: 'Plugins' })).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /^Add a plugin$/ })).not.toBeInTheDocument()
    expect(screen.queryByText('This unit has no targets yet')).not.toBeInTheDocument()
    await userEvent.click(catalog.getByRole('button', { name: 'Add Uptime' }))
    const sheet = within(await screen.findByRole('dialog', { name: 'Add a plugin' }))
    expect(sheet.getByRole('radio', { name: /Uptime/ })).toBeChecked()
  })

  it('draw nothing of them for a node that does not list the capability, and keep the empty tab’s words', async () => {
    open({ plugins: undefined })
    expect(await screen.findByText('This unit has no targets yet', {}, { timeout: 5000 })).toBeInTheDocument()
    expect(screen.queryByRole('region', { name: 'Plugins' })).not.toBeInTheDocument()
  })

  it('draw a unit whose plugins have no rule as the empty tab it is', async () => {
    open({ unitPanels: sample.unit.panels.map((panel) => ({ ...panel, rules: [] })) })
    expect(await screen.findByText('This unit has no targets yet', {}, { timeout: 5000 })).toBeInTheDocument()
    await waitFor(async () => expect((await plugins()).queryByText(SCOPE)).not.toBeInTheDocument())
  })
})
