import { Suspense } from 'react'
import { focusManager, QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act, render, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { ApiProvider } from '@/api/context'
import { I18nProvider } from '@/i18n'
import { chartOf } from '@/mock/features/chart'
import { renderApp } from '@/test/render'
import { createTargetNode, type TargetNodeOptions } from '@/test/targetNode'
import GoalTab from './GoalTab'

// What the 目標 tab reads again after a change of a target, and what it says before the node has told the identity again: the window the answer alone fills.

beforeEach(() => vi.useFakeTimers({ toFake: ['Date'], shouldAdvanceTime: true, now: new Date('2026-11-24T12:00:00Z') }))
afterEach(() => vi.useRealTimers())

const open = (options: TargetNodeOptions = {}, unit = 'app') => {
  const target = createTargetNode(options)
  renderApp({ path: `/org/acme/${unit}?tab=goal`, node: target.node, client: target.client, enrolled: true })
  return target
}
const card = async (name: string) => within(await screen.findByRole('article', { name }, { timeout: 5000 }))
const waitingLines = () => screen.queryAllByRole('status').filter((one) => /waits for the root key's signature/.test(one.textContent ?? ''))
/** The KPIs of the changes that the one line stands for. */
const listedKpis = () => waitingLines().flatMap((line) => within(line).getAllByRole('button', { hidden: true, expanded: false })).filter((row) => row.closest('li') !== null).map((row) => row.firstElementChild?.textContent)
const ask = async (kpi: string, value: string) => {
  const user = userEvent.setup()
  await user.click(await (await card(kpi)).findByRole('button', { name: /^Edit target for / }, { timeout: 5000 }))
  const dialog = within(await screen.findByRole('dialog'))
  const field = dialog.getByLabelText('Value')
  await user.clear(field)
  await user.type(field, value)
  await user.click(dialog.getByRole('button', { name: 'Ask for the change' }))
}
const quiet = () => act(async () => { await new Promise((resolve) => setTimeout(resolve, 600)) })

beforeAll(() => {
  Object.defineProperty(HTMLDialogElement.prototype, 'showModal', { configurable: true, value: function (this: HTMLDialogElement) { this.setAttribute('open', '') } })
  Object.defineProperty(HTMLDialogElement.prototype, 'close', { configurable: true, value: function (this: HTMLDialogElement) { this.removeAttribute('open') } })
})
afterAll(() => {
  Reflect.deleteProperty(HTMLDialogElement.prototype, 'showModal')
  Reflect.deleteProperty(HTMLDialogElement.prototype, 'close')
})

describe('the tab and the sheet', () => {
  it('opens the sheet named for the unit, and Cancel takes it away', async () => {
    open()
    const user = userEvent.setup()
    await user.click(await (await card('Activation')).findByRole('button', { name: /^Edit target for / }, { timeout: 5000 }))
    const dialog = await screen.findByRole('dialog', { name: 'App: target' })
    await user.click(within(dialog).getByRole('button', { name: 'Cancel' }))
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull())
  })

  it('opens the dialog for a new target with the numbers to choose from, the first of those the unit has none for first', async () => {
    open()
    const user = userEvent.setup()
    await user.click(await screen.findByRole('button', { name: 'Add a target' }, { timeout: 5000 }))
    const dialog = within(await screen.findByRole('dialog', { name: 'Add a target' }))
    expect((await dialog.findAllByRole('listitem'))[0]).toHaveTextContent('Monthly revenue')
  })
})

describe('a change held for one KPI', () => {
  it('stops Edit of that KPI’s card and no other, and the other card still opens its sheet', async () => {
    const target = open({}, 'product')
    await ask('Monthly revenue', '6000000')
    await waitFor(() => expect(waitingLines()).toHaveLength(1))
    expect((await card('Monthly revenue')).getByRole('button', { name: /^Edit target for / })).toBeDisabled()
    expect((await card('Activation')).getByRole('button', { name: /^Edit target for / })).toBeEnabled()
    expect(target.writes).toHaveLength(1)
  })
})

describe('after the node answered a change', () => {
  it('reads the identity again and nothing else when the change is held', async () => {
    const target = open()
    await card('Activation')
    await quiet()
    const before = { ...target.reads }
    await ask('Activation', '45')
    await waitFor(() => expect(waitingLines()).toHaveLength(1))
    await quiet()
    expect(target.reads.me).toBeGreaterThan(before.me)
    expect(target.reads.chart, 'a held change is not in the chart yet').toBe(before.chart)
    expect(target.reads.about).toBe(before.about)
    expect(target.reads.definition).toBe(before.definition)
  })

  it('reads the identity and the chart again, and nothing else, when the root key signed at once', async () => {
    const target = open({ answer: 'signed' })
    await card('Activation')
    await quiet()
    const before = { ...target.reads }
    await ask('Activation', '45')
    await waitFor(async () => expect((await card('Activation')).getByText('Target 45%, by Mar 31, 2027')).toBeInTheDocument(), { timeout: 5000 })
    await quiet()
    expect(target.reads.chart).toBe(before.chart + 1)
    expect(target.reads.me).toBeGreaterThan(before.me)
    expect(target.reads.about).toBe(before.about)
    expect(target.reads.definition).toBe(before.definition)
  })

  it('says it waits from the answer alone while the identity has not been read again, and still does when it cannot be read', async () => {
    let release: () => void = () => undefined
    const meAfterWrite = new Promise<void>((resolve) => { release = resolve })
    open({ meAfterWrite })
    await ask('Activation', '45')
    await waitFor(() => expect(waitingLines()).toHaveLength(1))
    expect(waitingLines()[0]).toHaveTextContent('to 45% by Mar 31, 2027 waits for the root key')
    expect((await card('Activation')).getByRole('button', { name: /^Edit target for / })).toBeDisabled()
    release()
    await quiet()
    expect(waitingLines()).toHaveLength(1)
  })

  it('keeps saying it waits when the identity cannot be read after the change, since nothing says the change is gone', async () => {
    open({ meAfterWrite: 500 })
    await ask('Activation', '45')
    await waitFor(() => expect(waitingLines()).toHaveLength(1))
    await quiet()
    expect(waitingLines()).toHaveLength(1)
    expect((await card('Activation')).getByRole('button', { name: /^Edit target for / })).toBeDisabled()
  })
})

describe('toward a node that does not list targetChanges', () => {
  it('does not read the definition, which only the offer of a change needs', async () => {
    const target = open({ capability: false })
    await card('Activation')
    await quiet()
    expect(target.reads.definition).toBe(0)
    expect(screen.queryByRole('button', { name: /^Edit target for / })).toBeNull()
  })
})

describe('after a change the root key signed at once', () => {
  it('says nothing of waiting while the identity has not been read again', async () => {
    const meAfterWrite = new Promise<void>(() => undefined)
    const target = open({ answer: 'signed', meAfterWrite })
    await ask('Activation', '45')
    await waitFor(async () => expect((await card('Activation')).getByText('Target 45%, by Mar 31, 2027')).toBeInTheDocument(), { timeout: 5000 })
    await quiet()
    expect(waitingLines()).toHaveLength(0)
    expect(target.writes).toHaveLength(1)
  })
})

describe('after a change that is no longer held', () => {
  it('reads the chart once and nothing else the page keeps', async () => {
    const target = open()
    await ask('Activation', '45')
    await waitFor(() => expect(waitingLines()).toHaveLength(1))
    await quiet()
    const before = { ...target.reads }
    await act(async () => { target.drop() })
    try {
      await act(async () => { focusManager.setFocused(false); focusManager.setFocused(true) })
      await waitFor(() => expect(waitingLines()).toHaveLength(0), { timeout: 5000 })
      await quiet()
    } finally {
      focusManager.setFocused(undefined)
    }
    expect(target.reads.chart).toBe(before.chart + 1)
    expect(target.reads.about).toBe(before.about)
    expect(target.reads.definition).toBe(before.definition)
  })
})

describe('a unit the chart does not list', () => {
  it('is offered nothing to the owner, and is drawn without failing', async () => {
    const target = createTargetNode()
    const chart = chartOf('acme', 'goals')
    if (chart === undefined) throw new Error('the goals chart is part of the mock node')
    const queries = new QueryClient({ defaultOptions: { queries: { retry: false } } })
    render(<I18nProvider initial="en"><ApiProvider client={target.client}><QueryClientProvider client={queries}><Suspense fallback="Reading"><GoalTab org="acme" chart={chart} unit="gone" /></Suspense></QueryClientProvider></ApiProvider></I18nProvider>)
    await screen.findByRole('heading', { level: 3 })
    await waitFor(() => expect(target.reads.about).toBeGreaterThan(0))
    await waitFor(() => expect(target.reads.me).toBeGreaterThan(0))
    await quiet()
    // Neither the button of a new target, nor the start of a unit with none, nor the button of a signed one.
    expect(screen.queryByRole('button', { name: /^(Add a target|Edit)$/ })).toBeNull()
    expect(screen.queryByRole('heading', { name: 'Set a target' })).toBeNull()
  })
})

describe('a change asked for while another one of the unit already waits', () => {
  const held = [{ id: 'a', org: 'acme', kind: 'setTarget', member: 'alice', unit: 'product', kpi: 'activation', value: '45', by: '2027-03-31', what: 'x', receivedAt: '2026-11-24T11:00:00Z' }] as const

  it('says the new one waits too, and stops its Edit, while the identity has not been read again', async () => {
    let release: () => void = () => undefined
    const meAfterWrite = new Promise<void>((resolve) => { release = resolve })
    open({ held, meAfterWrite }, 'product')
    await waitFor(async () => expect((await card('Activation')).getByRole('button', { name: /^Edit target for / })).toBeDisabled())
    await ask('Monthly revenue', '6000000')
    await waitFor(() => expect(listedKpis()).toEqual(['Activation', 'Monthly revenue']))
    expect((await card('Monthly revenue')).getByRole('button', { name: /^Edit target for / })).toBeDisabled()
    release()
    await quiet()
    expect(listedKpis()).toEqual(['Activation', 'Monthly revenue'])
  })

  it('keeps saying it when the identity cannot be read after the change', async () => {
    open({ held, meAfterWrite: 500 }, 'product')
    await waitFor(async () => expect((await card('Activation')).getByRole('button', { name: /^Edit target for / })).toBeDisabled())
    await ask('Monthly revenue', '6000000')
    await quiet()
    expect(listedKpis()).toEqual(['Activation', 'Monthly revenue'])
    expect((await card('Monthly revenue')).getByRole('button', { name: /^Edit target for / })).toBeDisabled()
  })
})
