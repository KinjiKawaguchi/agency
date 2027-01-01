import { Suspense } from 'react'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import type { Me, RootChangeRef, UnitBudgets } from '@/api/clientApi'
import { createApiClient } from '@/api/client'
import { ApiProvider } from '@/api/context'
import { I18nProvider } from '@/i18n'
import { budgetChart } from '@/test/unitBudget'
import { UnitWeekly } from './UnitWeekly'

const pending = (value: number | 'clear'): RootChangeRef => ({ id: 'budget-1', org: 'acme', kind: value === 'clear' ? 'clearUnitBudget' : 'setUnitBudget', unit: 'research', member: 'alice', what: 'Change the research budget', receivedAt: '2026-12-03T00:00:00Z', ...(value === 'clear' ? {} : { weeklyBudgetUsd: value }) })

function show(options: { cap?: number | null; root?: boolean; guest?: boolean; capability?: boolean; meStatus?: number; writeStatus?: number; writeError?: string; writeFailure?: Error; signed?: boolean; held?: RootChangeRef[]; locale?: 'en' | 'ja'; wait?: Promise<void>; meAfterWrite?: Promise<void>; exceeded?: string[] } = {}) {
  const writes: { path: string; body: unknown; token: string | null }[] = []
  const meReads = { count: 0 }
  let held = options.held
  let capability = options.capability !== false
  let cap = options.cap === null ? undefined : options.cap === undefined ? 50 : options.cap
  const me = (): Me => ({ account: { id: 'alice', label: 'Alice', fingerprint: 'a1' }, orgs: [{ id: 'acme', label: 'Sample', isRoot: options.root !== false, teams: [] }], funding: [], ...(options.guest ? { guest: { member: 'alice', org: 'acme' } } : {}), ...(held === undefined ? {} : { rootChanges: held }) })
  const budgets = (): UnitBudgets => ({ org: 'acme', weekStart: '2026-11-30', generatedAt: '2026-12-03T00:00:00Z', total: { spentUsd: 10 }, units: [
    { unit: 'design', capUsd: 100, spentUsd: 10, state: 'ok' }, { unit: 'product', capUsd: 30, spentUsd: 0, state: 'ok' },
    { unit: 'lab', capUsd: 50, spentUsd: 0, state: 'ok' },
    { unit: 'research', spentUsd: 10, ...(cap === undefined ? {} : { capUsd: cap, state: 'ok' as const }) },
  ] })
  const api = createApiClient(async request => {
    const path = new URL(request.url).pathname
    if (request.method === 'POST') {
      const body = await request.json() as { weeklyBudgetUsd?: number }
      writes.push({ path, body, token: request.headers.get('x-agency-token') })
      await options.wait
      if (options.writeFailure !== undefined) throw options.writeFailure
      if (options.writeStatus !== undefined) return Response.json({ error: options.writeError ?? 'fixture refusal' }, { status: options.writeStatus })
      const value = path.endsWith('/clear') ? 'clear' : body.weeklyBudgetUsd!
      if (options.signed) { cap = value === 'clear' ? undefined : value; return Response.json({ org: 'acme', unit: 'research', version: 2, exceeded: options.exceeded ?? [] }) }
      held = [pending(value)]
      return Response.json({ pending: 'budget-1', message: 'Sign it', exceeded: options.exceeded ?? ['design'] }, { status: 202 })
    }
    if (path === '/api/about') return Response.json({ capabilities: !capability ? ['unitBudgets'] : ['unitBudgets', 'unitBudgetChanges'] })
    if (path === '/api/me' && writes.length > 0) await options.meAfterWrite
    if (path === '/api/me') meReads.count += 1
    if (path === '/api/me') return options.meStatus === undefined ? Response.json(me()) : Response.json({ error: 'identity unavailable' }, { status: options.meStatus })
    if (path === '/api/orgs/acme/budget') return Response.json(budgets())
    throw new Error(`Unexpected call ${path}`)
  })
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  render(<I18nProvider initial={options.locale ?? 'en'}><ApiProvider client={api}><QueryClientProvider client={client}><Suspense fallback="Reading"><UnitWeekly org="acme" chart={budgetChart} unit="research" /></Suspense></QueryClientProvider></ApiProvider></I18nProvider>)
  return { writes, meReads, client, disableWriteCapability: async () => { capability = false; await client.invalidateQueries({ queryKey: ['about'] }) }, sign: async () => { held = undefined; cap = 80; await client.invalidateQueries({ queryKey: ['me'] }) } }
}

async function open(locale: 'en' | 'ja' = 'en') {
  const user = userEvent.setup()
  await user.click(await screen.findByRole('button', { name: locale === 'ja' ? /^(編集|予算を決める)$/ : /^(Edit|Set budget)$/ }))
  const dialog = await screen.findByRole('dialog', { name: /調査/ })
  return { user, dialog, input: within(dialog).getByRole('textbox'), submit: within(dialog).getByRole('button', { name: locale === 'ja' ? '変更を送る' : 'Ask for the change' }) }
}

describe('the budget change sheet', () => {
  beforeAll(() => {
    // jsdom has no native dialog methods; the browser suite checks focus and Escape.
    Object.defineProperty(HTMLDialogElement.prototype, 'showModal', { configurable: true, value: function (this: HTMLDialogElement) { this.setAttribute('open', '') } })
    Object.defineProperty(HTMLDialogElement.prototype, 'close', { configurable: true, value: function (this: HTMLDialogElement) { this.removeAttribute('open') } })
  })
  afterAll(() => { Reflect.deleteProperty(HTMLDialogElement.prototype, 'showModal'); Reflect.deleteProperty(HTMLDialogElement.prototype, 'close') })
  it.each([{ root: false }, { guest: true }, { capability: false }, { meStatus: 403 }, { meStatus: 404 }])('offers no write without owner, root and capability %j', async options => {
    const { client, writes } = show(options)
    await screen.findByText('/ $50')
    await waitFor(() => expect(client.isFetching()).toBe(0))
    // Settle the lazy controls too: a premature absence assertion would miss an incorrectly admitted reader.
    await act(async () => { await import('./OwnerBudgetActions') })
    expect(screen.queryByRole('button', { name: /Edit|Set budget/ })).toBeNull()
    expect(screen.queryByRole('button', { name: 'Remove the budget' })).toBeNull()
    expect(writes).toEqual([])
    expect(screen.queryByRole('alert')).toBeNull()
  })
  it('asks who the viewer is once, not again after a failure, so an outage does not make a storm of reads', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true })
    try {
      const { client, meReads } = show({ meStatus: 503 })
      await screen.findByText('/ $50')
      await waitFor(() => expect(client.isFetching()).toBe(0))
      await act(async () => { await vi.advanceTimersByTimeAsync(5_000) })
      expect(meReads.count).toBe(1)
    } finally { vi.useRealTimers() }
  })
  it('hides editing when only the write capability is removed, keeping unit budgets readable', async () => {
    const view = show()
    expect(await screen.findByRole('button', { name: 'Edit' })).toBeEnabled()
    await act(view.disableWriteCapability)
    await waitFor(() => expect(screen.queryByRole('button', { name: 'Edit' })).toBeNull())
    expect(screen.queryByRole('button', { name: 'Remove the budget' })).toBeNull()
    expect(screen.getByText('/ $50')).toBeInTheDocument()
  })
  it('keeps the current value while held, then reads the signed value', async () => {
    const view = show()
    const { user, input, submit } = await open()
    expect(input).toHaveValue('50')
    expect(submit).toBeDisabled()
    await user.clear(input); await user.type(input, '80'); await user.click(submit)
    expect(await screen.findByRole('status')).toHaveTextContent("A change of the weekly budget to $80 waits for the root key's signature. Until it is signed, the budget stays $50.")
    expect(screen.getByText('/ $50')).toBeInTheDocument()
    expect(screen.queryByRole('dialog', { name: /調査/ })).toBeNull()
    expect(screen.getByRole('button', { name: 'Edit' })).toBeDisabled()
    expect(view.writes).toEqual([{ path: '/api/orgs/acme/units/research/budget', body: { weeklyBudgetUsd: 80 }, token: expect.any(String) }])
    await act(view.sign)
    expect(await screen.findByText('/ $80')).toBeInTheDocument()
    expect(screen.queryByRole('status')).toBeNull()
  })
  it('keeps the receipt and disables Edit while the next identity read is unanswered', async () => {
    let release!: () => void
    const meAfterWrite = new Promise<void>(resolve => { release = resolve })
    const view = show({ meAfterWrite })
    const { user, input, submit } = await open()
    try {
      await user.clear(input); await user.type(input, '80'); await user.click(submit)
      await waitFor(() => expect(screen.queryByRole('dialog', { name: /調査/ })).toBeNull())
      expect(screen.getByRole('status')).toHaveTextContent('A change of the weekly budget to $80 waits')
      expect(screen.getByRole('button', { name: 'Edit' })).toBeDisabled()
      expect(view.client.isFetching({ queryKey: ['me'] })).toBe(1)
    } finally { await act(async () => { release() }) }
  })
  it.each([false, true])('shows the node’s exceeded units after acceptance (signed=%s)', async signed => {
    show({ signed, exceeded: ['research'] })
    const { user, input, submit } = await open()
    await user.clear(input); await user.type(input, '40'); await user.click(submit)
    const notice = await screen.findByRole('region', { name: '調査' })
    expect(notice).toHaveTextContent(signed ? "More is given than this unit's budget" : "Once signed, more is given than this unit's budget")
    expect(notice).toHaveTextContent(signed ? "The units below have $50 in total; this unit's budget is $40." : "The units below have $50 in total; this unit's budget will be $40.")
    expect(screen.queryByRole('alert')).toBeNull()
    expect(screen.queryByRole('dialog', { name: /調査/ })).toBeNull()
    expect(await screen.findByText(signed ? '/ $40' : '/ $50')).toBeInTheDocument()
  })
  it('goes on Escape, but stays while the node has not answered what was sent', async () => {
    let release!: () => void
    show({ wait: new Promise<void>(resolve => { release = resolve }) })
    const escape = (dialog: HTMLElement) => fireEvent(dialog, new Event('cancel', { cancelable: true }))
    const first = await open()
    escape(first.dialog)
    expect(screen.queryByRole('dialog', { name: /調査/ })).toBeNull()
    const { user, dialog, input, submit } = await open()
    try {
      await user.clear(input); await user.type(input, '80'); await user.click(submit)
      escape(dialog)
      expect(screen.getByRole('dialog', { name: /調査/ })).toBeInTheDocument()
      expect(input).toHaveValue('80')
    } finally { await act(async () => { release() }) }
    await waitFor(() => expect(screen.queryByRole('dialog', { name: /調査/ })).toBeNull())
  })
  it('sends clear with an empty body and keeps the budget until signed', async () => {
    const { writes } = show()
    const { user, dialog, input, submit } = await open()
    await user.clear(input); await user.type(input, '80')
    expect(submit).toBeEnabled()
    await user.click(within(dialog).getByRole('button', { name: 'Remove the budget' }))
    expect(screen.queryByRole('dialog', { name: /調査/ })).toBeNull()
    expect(await screen.findByRole('status')).toHaveTextContent("Taking the weekly budget off waits for the root key's signature. Until it is signed, the budget stays $50.")
    expect(writes).toEqual([{ path: '/api/orgs/acme/units/research/budget/clear', body: {}, token: expect.any(String) }])
  })
  it('sets a budget from the unset line, and edits an existing budget from the weekly heading', async () => {
    show({ cap: null })
    const set = await screen.findByRole('button', { name: 'Set budget' })
    expect(set.closest('.budget-unset')).toHaveTextContent('No budget is set')
    expect(document.querySelector('.part-head')).not.toContainElement(set)
    cleanup()
    show()
    const edit = await screen.findByRole('button', { name: 'Edit' })
    expect(document.querySelector('.budget-weekly .part-head')).toContainElement(edit)
    expect(document.querySelector('.budget-unset')).toBeNull()
  })
  it('offers removal only in Edit and clears a signed budget immediately', async () => {
    const { writes } = show({ signed: true })
    await screen.findByRole('button', { name: 'Edit' })
    expect(screen.queryByRole('button', { name: 'Remove the budget' })).toBeNull()
    const { user, dialog } = await open()
    const remove = within(dialog).getByRole('button', { name: 'Remove the budget' })
    expect(remove).toHaveAttribute('type', 'button')
    await user.click(remove)
    expect(await screen.findByText('No budget is set')).toBeInTheDocument()
    expect(screen.queryByRole('status')).toBeNull()
    expect(writes).toHaveLength(1)
  })
  it.each([403, 404])('prevents both writes after refusal of a removal (%i)', async writeStatus => {
    const { writes } = show({ writeStatus })
    const { user, input, submit, dialog } = await open()
    const remove = within(dialog).getByRole('button', { name: 'Remove the budget' })
    await user.type(input, '1')
    expect(submit).toBeEnabled()
    await user.click(remove)
    await within(dialog).findByRole('alert')
    expect(remove).toBeDisabled()
    expect(submit).toBeDisabled()
    expect(writes).toHaveLength(1)
  })
  it('allows just one request while removal is in flight', async () => {
    let release!: () => void
    const { writes } = show({ wait: new Promise<void>(resolve => { release = resolve }) })
    const { user, input, submit, dialog } = await open()
    const remove = within(dialog).getByRole('button', { name: 'Remove the budget' })
    try {
      await user.type(input, '1')
      await user.click(remove)
      expect(remove).toBeDisabled()
      expect(submit).toBeDisabled()
      await user.click(submit)
      await user.click(remove)
      expect(writes).toHaveLength(1)
    } finally { await act(async () => { release() }) }
  })
  it('does not offer another removal while a change waits for the root key', async () => {
    show()
    const { user, input, submit } = await open()
    await user.clear(input); await user.type(input, '80'); await user.click(submit)
    await screen.findByRole('status')
    expect(screen.getByRole('button', { name: 'Edit' })).toBeDisabled()
    expect(screen.queryByRole('button', { name: 'Remove the budget' })).toBeNull()
  })
  it('allows zero, never invents a cap while unset, and offers no removal', async () => {
    show({ cap: null })
    const { user, dialog, input, submit } = await open()
    expect(input).toHaveValue(''); expect(submit).toBeDisabled()
    expect(screen.queryByText('Enter a whole number of US dollars, 0 or more.')).toBeNull()
    expect(within(dialog).queryByRole('button', { name: 'Remove the budget' })).toBeNull()
    expect(screen.queryByRole('button', { name: 'Remove the budget' })).toBeNull()
    await user.type(input, '0'); await user.click(submit)
    expect(await screen.findByRole('status')).toHaveTextContent('Until it is signed, this unit has no weekly budget.')
    expect(screen.getByText('No budget is set')).toBeInTheDocument()
  })
  it('prevents invalid drafts and describes their error', async () => {
    const { writes } = show()
    const { user, input, submit } = await open()
    for (const value of ['-1', '1.5', 'abc', '']) {
      await user.clear(input); if (value) await user.type(input, value)
      expect(submit).toBeDisabled()
      expect(input).toHaveAccessibleDescription(/Enter a whole number/)
    }
    expect(writes).toEqual([])
  })
  it.each([
    [403, 'The node does not allow this.'],
    [404, 'It is no longer there. Open the page again to check.'],
    [409, 'The node did not accept it: “fixture refusal”'],
    [400, 'The node did not accept it: “fixture refusal”'],
    [422, 'The node did not accept it.'],
  ])('keeps the draft inside the sheet on %i, and says what the node answered in our words', async (writeStatus, words) => {
    show({ writeStatus })
    const { user, input, submit, dialog } = await open()
    await user.clear(input); await user.type(input, '1000001'); await user.click(submit)
    // The node's own sentence is on the screen only as the reason of a 400 and a 409.
    expect(await within(dialog).findByRole('alert')).toHaveTextContent(new RegExp(`^${words.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}$`))
    expect(input).toHaveValue('1000001')
    expect(screen.getByText('/ $50')).toBeInTheDocument()
    if (writeStatus === 403 || writeStatus === 404) expect(submit).toBeDisabled()
  })
  it.each(['en', 'ja'] as const)('localizes a 503 and keeps the draft available to send again (%s)', async locale => {
    const nodeText = 'org acme is being changed by a command on this node; try again in a moment'
    const { writes } = show({ locale, writeStatus: 503, writeError: nodeText })
    const { user, input, submit, dialog } = await open(locale)
    await user.clear(input); await user.type(input, '80'); await user.click(submit)
    const status = await within(dialog).findByRole('status')
    expect(status).toHaveTextContent(locale === 'ja'
      ? 'ノードがいま、受け取れません。少し待って、もう一度送ってください。'
      : 'The node cannot take it right now. Wait a moment and send this again.')
    expect(status).toHaveClass('muted')
    expect(within(dialog).queryByRole('alert')).not.toBeInTheDocument()
    expect(dialog).not.toHaveTextContent(nodeText)
    expect(status).not.toHaveTextContent(/refused|受け付けませんでした/)
    expect(input).toHaveValue('80')
    expect(input).toBeEnabled(); expect(submit).toBeEnabled()
    expect(writes).toHaveLength(1)
    await user.click(submit)
    await waitFor(() => expect(writes).toHaveLength(2))
    expect(writes.map(write => write.body)).toEqual([{ weeklyBudgetUsd: 80 }, { weeklyBudgetUsd: 80 }])
  })
  it.each(['en', 'ja'] as const)('keeps removal available after a 503 (%s)', async locale => {
    const { writes } = show({ locale, writeStatus: 503, writeError: 'private node diagnostic' })
    const { user, dialog } = await open(locale)
    const remove = within(dialog).getByRole('button', { name: locale === 'ja' ? '予算を外す' : 'Remove the budget' })
    await user.click(remove)
    await screen.findByRole('status')
    expect(document.body).not.toHaveTextContent('private node diagnostic')
    expect(remove).toBeEnabled()
    await user.click(remove)
    await waitFor(() => expect(writes).toHaveLength(2))
    expect(writes.map(write => write.path)).toEqual(Array(2).fill('/api/orgs/acme/units/research/budget/clear'))
  })
  it.each(['en', 'ja'] as const)('still shows a 409 as a refusal with its reason (%s)', async locale => {
    show({ locale, writeStatus: 409, writeError: 'fixture conflict' })
    const { user, input, submit, dialog } = await open(locale)
    await user.clear(input); await user.type(input, '80'); await user.click(submit)
    expect(await within(dialog).findByRole('alert')).toHaveTextContent(locale === 'ja'
      ? 'ノードが受け付けませんでした: 「fixture conflict」' : 'The node did not accept it: “fixture conflict”')
    expect(input).toHaveValue('80'); expect(submit).toBeEnabled()
  })
  it.each(([302, 500] as const).flatMap(writeStatus => (['en', 'ja'] as const).map(locale => ({ writeStatus, locale }))))('says the node could not answer for HTTP $writeStatus, never a refusal or a busy node, and not its own sentence ($locale)', async ({ writeStatus, locale }) => {
    show({ locale, writeStatus, writeError: 'fixture server failure' })
    const { user, input, submit, dialog } = await open(locale)
    await user.clear(input); await user.type(input, '80'); await user.click(submit)
    expect(await within(dialog).findByRole('alert')).toHaveTextContent(locale === 'ja' ? /^ノードがいま、答えを返せませんでした。少し待って、もう一度試してください。$/ : /^The node could not answer just now\. Try again in a moment\.$/)
    expect(dialog).not.toHaveTextContent('fixture server failure')
    expect(within(dialog).queryByRole('status')).not.toBeInTheDocument()
    expect(input).toHaveValue('80'); expect(submit).toBeEnabled()
  })
  it.each(['en', 'ja'] as const)('keeps a transport failure distinct from a node refusal (%s)', async locale => {
    show({ locale, writeFailure: new TypeError('fixture connection failure') })
    const { user, input, submit, dialog } = await open(locale)
    await user.clear(input); await user.type(input, '80'); await user.click(submit)
    expect(await within(dialog).findByRole('alert')).toHaveTextContent(locale === 'ja' ? /^ノードに接続できません。少し待って、もう一度試してください。$/ : /^The node cannot be reached\. Try again in a moment\.$/)
    expect(dialog).not.toHaveTextContent('fixture connection failure')
    expect(within(dialog).queryByRole('status')).not.toBeInTheDocument()
    expect(input).toHaveValue('80'); expect(submit).toBeEnabled()
  })
  it('allows an over-allocation and refreshes immediately signed values without a waiting notice', async () => {
    show({ signed: true })
    const { user, input, submit } = await open()
    await user.clear(input); await user.type(input, '80')
    expect(screen.getByText(/This value gives \$110 in total, above the parent unit's budget of \$100/)).toBeInTheDocument()
    expect(submit).toBeEnabled(); await user.click(submit)
    expect(await screen.findByText('/ $80')).toBeInTheDocument()
    expect(screen.queryByRole('status')).toBeNull()
    expect(screen.queryByRole('dialog', { name: /調査/ })).toBeNull()
  })
  it('shows a previously held change only for this org and unit, in the approved Japanese words', async () => {
    show({ locale: 'ja', held: [pending(800)] })
    // What stands in for the code while it loads is a status too, so the words are waited for and not the first status.
    await waitFor(() => expect(screen.getByRole('status')).toHaveTextContent('週次予算を $800 にする変更が、組織の鍵の署名を待っています。署名されるまで、今の $50 のままです。'))
  })
  it('does not confuse another unit or org’s held change with this one', async () => {
    show({ held: [{ ...pending(800), org: 'other' }, { ...pending(800), unit: 'product' }, { ...pending(800), kind: 'setTarget' }] })
    expect(await screen.findByRole('button', { name: 'Edit' })).toBeEnabled()
    expect(screen.queryByRole('status')).toBeNull()
  })
})
