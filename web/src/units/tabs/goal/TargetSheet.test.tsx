import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import type { Kpi } from '../../../../../bindings/Kpi'
import { createApiClient } from '../../../api/client'
import { ApiProvider } from '../../../api/context'
import { I18nProvider } from '../../../i18n'
import TargetSheet, { type SheetMode } from './TargetSheet'
import type { TargetChangeAnswer, TargetRequest } from './targetChanges'

// The sheet on its own: what it draws for a KPI, what its form lets through, and what it asks the node. The tab's tests (GoalTabTargets.test.tsx) have it in the page.

const KPIS = {
  revenue: { id: 'revenue', label: 'Monthly revenue', kind: 'business', unit: 'money', currency: 'JPY', goodWhen: 'higher' },
  activation: { id: 'activation', label: 'Activation', kind: 'product', unit: 'percent', goodWhen: 'higher' },
  satisfaction: { id: 'satisfaction', label: 'Satisfaction', kind: 'product', unit: 'ratio', goodWhen: 'higher' },
  leadTime: { id: 'lead-time', label: 'Lead time', kind: 'product', unit: 'seconds', goodWhen: 'lower' },
  signups: { id: 'signups', label: 'Sign-ups', kind: 'product', unit: 'count', goodWhen: 'higher' },
} as const satisfies Record<string, Kpi>

interface Shown {
  wait?: Promise<void>
  status?: number
  locale?: 'en' | 'ja'
}

function show(mode: SheetMode, { wait, status, locale = 'en' }: Shown = {}) {
  const writes: { path: string; body: unknown }[] = []
  const completed: { answer: TargetChangeAnswer; request: TargetRequest }[] = []
  const onClose = vi.fn()
  const client = createApiClient(async (request) => {
    // A request with no body is still a request the sheet sent: it is recorded, with no body.
    writes.push({ path: new URL(request.url).pathname, body: await request.json().catch(() => undefined) })
    await wait
    if (status !== undefined) return Response.json({ error: 'No.' }, { status })
    return Response.json({ pending: 'p1', message: 'Held.' }, { status: 202 })
  })
  const queries = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  const view = render(
    <I18nProvider initial={locale}><ApiProvider client={client}><QueryClientProvider client={queries}>
      <TargetSheet org="acme" unit="app" unitLabel="App" mode={mode} onClose={onClose} onComplete={(answer, request) => completed.push({ answer, request })} />
    </QueryClientProvider></ApiProvider></I18nProvider>,
  )
  const dialog = within(screen.getByRole('dialog'))
  return { writes, completed, onClose, dialog, view, user: userEvent.setup(), form: () => screen.getByRole('dialog').querySelector('form') as HTMLFormElement }
}

/** What the sheet has sent by now: a request goes out after the form's own checks, a moment later. */
const flush = () => act(async () => { await new Promise((resolve) => setTimeout(resolve, 40)) })

const OWN = { kpi: 'activation', value: '41.5', by: '2027-03-31' }
const editing = (kpi: Kpi = KPIS.activation, own = OWN): SheetMode => ({ kpi, own })
const choosing = (...choices: Kpi[]): SheetMode => ({ choices })

// A modal dialog takes the focus into itself, as the browser's does.
const showModal = vi.fn(function (this: HTMLDialogElement) { this.setAttribute('open', ''); this.querySelector<HTMLElement>('input, select')?.focus() })
const closeDialog = vi.fn(function (this: HTMLDialogElement) { this.removeAttribute('open') })
beforeAll(() => {
  Object.defineProperty(HTMLDialogElement.prototype, 'showModal', { configurable: true, value: showModal })
  Object.defineProperty(HTMLDialogElement.prototype, 'close', { configurable: true, value: closeDialog })
})
afterAll(() => {
  Reflect.deleteProperty(HTMLDialogElement.prototype, 'showModal')
  Reflect.deleteProperty(HTMLDialogElement.prototype, 'close')
})
beforeEach(() => { showModal.mockClear(); closeDialog.mockClear() })

describe('the sheet and the page', () => {
  it('opens as a modal dialog named for the unit, and gives the focus back to what opened it when it goes', () => {
    const opener = document.createElement('button')
    document.body.append(opener)
    opener.focus()
    const { view } = show(editing())
    expect(showModal).toHaveBeenCalledTimes(1)
    expect(screen.getByRole('dialog', { name: 'App: target' })).toBeInTheDocument()
    view.unmount()
    expect(closeDialog).toHaveBeenCalledTimes(1)
    expect(opener).toHaveFocus()
    opener.remove()
  })

  it('asks to close with Escape and with Cancel, and sends nothing', async () => {
    const { dialog, onClose, user, writes } = show(editing())
    fireEvent(screen.getByRole('dialog'), new Event('cancel'))
    expect(onClose).toHaveBeenCalledTimes(1)
    await user.click(dialog.getByRole('button', { name: 'Cancel' }))
    expect(onClose).toHaveBeenCalledTimes(2)
    expect(writes).toEqual([])
  })
})

describe('a sheet for a KPI the unit has no target for', () => {
  it('lists the choices by their labels, starts on the first, and has no value and no day yet', () => {
    const { dialog } = show(choosing(KPIS.revenue, KPIS.activation))
    const select = dialog.getByLabelText('KPI')
    expect(within(select).getAllByRole('option').map((one) => one.textContent)).toEqual(['Monthly revenue', 'Activation'])
    expect(select).toHaveValue('revenue')
    expect(dialog.getByLabelText('Value')).toHaveValue('')
    expect(dialog.getByLabelText('Deadline')).toHaveValue('')
    expect(dialog.getByLabelText('Deadline')).toHaveAttribute('aria-invalid', 'false')
    expect(dialog.getByRole('button', { name: 'Ask for the change' })).toBeDisabled()
    expect(dialog.queryByRole('button', { name: 'Remove the target' })).toBeNull()
    expect(dialog.queryByText(/^Write /)).toBeNull()
    expect(dialog.queryByText('Choose a date')).toBeNull()
  })

  it('asks for the KPI that is chosen, with the value and the day as they were written', async () => {
    const { dialog, user, writes, completed } = show(choosing(KPIS.revenue, KPIS.activation))
    await user.selectOptions(dialog.getByLabelText('KPI'), 'activation')
    await user.type(dialog.getByLabelText('Value'), '41.5')
    await user.type(dialog.getByLabelText('Deadline'), '2027-03-31')
    await user.click(dialog.getByRole('button', { name: 'Ask for the change' }))
    await waitFor(() => expect(completed).toHaveLength(1))
    expect(writes).toEqual([{ path: '/api/orgs/acme/units/app/targets', body: { kpi: 'activation', value: '41.5', by: '2027-03-31' } }])
    expect(completed[0]?.answer).toEqual({ kind: 'held', data: { pending: 'p1', message: 'Held.' } })
    expect(completed[0]?.request).toEqual({ kind: 'set', input: { kpi: 'activation', value: '41.5', by: '2027-03-31' } })
  })

  it('writes the unit of the KPI beside the value, and changes it with the choice', async () => {
    const { dialog, user } = show(choosing(KPIS.revenue, KPIS.activation, KPIS.satisfaction, KPIS.leadTime, KPIS.signups))
    expect(dialog.getByText('JPY')).toBeInTheDocument()
    await user.selectOptions(dialog.getByLabelText('KPI'), 'activation')
    expect(dialog.getByText('%')).toBeInTheDocument()
    expect(dialog.queryByText('JPY')).toBeNull()
    await user.selectOptions(dialog.getByLabelText('KPI'), 'satisfaction')
    expect(dialog.getByText('×')).toBeInTheDocument()
    await user.selectOptions(dialog.getByLabelText('KPI'), 'lead-time')
    expect(dialog.getByText('such as 2d, 1.5h, 45m')).toBeInTheDocument()
    await user.selectOptions(dialog.getByLabelText('KPI'), 'signups')
    expect(dialog.queryByText(/^(%|×|JPY|such as 2d, 1.5h, 45m)$/)).toBeNull()
    expect(dialog.getByLabelText('Value').parentElement?.querySelector('span')).toBeNull()
  })

  it('says in Japanese how a duration is written, with the Japanese units', () => {
    const { dialog } = show(choosing(KPIS.leadTime), { locale: 'ja' })
    expect(dialog.getByText('例: 2日、1.5時間、45分')).toBeInTheDocument()
  })
})

describe('a sheet for a KPI in seconds', () => {
  const LEAD = { kpi: 'lead-time', value: '172800', by: '2027-03-31' }

  it('opens with the target as the card writes it, and nothing to ask until the text changes', () => {
    const { dialog } = show(editing(KPIS.leadTime, LEAD))
    expect(dialog.getByLabelText('Value')).toHaveValue('2d')
    expect(dialog.getByLabelText('Value')).toHaveAttribute('inputmode', 'text')
    expect(dialog.getByRole('button', { name: 'Ask for the change' })).toBeDisabled()
  })

  it('opens in Japanese with the card’s Japanese units', () => {
    const { dialog } = show(editing(KPIS.leadTime, { ...LEAD, value: '5400' }), { locale: 'ja' })
    expect(dialog.getByLabelText('値')).toHaveValue('1.5時間')
  })

  it.each([['2d', '172800'], ['1.5h', '5400'], ['45m', '2700'], ['1h30m', '5400'], ['1d 12h', '129600'], ['0m', '0'], ['−2h', '-7200']])('asks for %j as %s seconds', async (typed, seconds) => {
    const { dialog, user, writes, completed } = show(choosing(KPIS.leadTime))
    await user.type(dialog.getByLabelText('Value'), typed)
    await user.type(dialog.getByLabelText('Deadline'), '2027-03-31')
    await user.click(dialog.getByRole('button', { name: 'Ask for the change' }))
    await waitFor(() => expect(completed).toHaveLength(1))
    expect(writes).toEqual([{ path: '/api/orgs/acme/units/app/targets', body: { kpi: 'lead-time', value: seconds, by: '2027-03-31' } }])
  })

  it('asks in seconds for a target changed from the one the card shows', async () => {
    const { dialog, user, writes, completed } = show(editing(KPIS.leadTime, LEAD))
    await user.clear(dialog.getByLabelText('Value'))
    await user.type(dialog.getByLabelText('Value'), '3d')
    await user.click(dialog.getByRole('button', { name: 'Ask for the change' }))
    await waitFor(() => expect(completed).toHaveLength(1))
    expect(writes).toEqual([{ path: '/api/orgs/acme/units/app/targets', body: { kpi: 'lead-time', value: '259200', by: '2027-03-31' } }])
  })

  it('keeps the seconds of a target when only its deadline changes, whatever the card rounded', async () => {
    const { dialog, user, writes, completed } = show(editing(KPIS.leadTime, { ...LEAD, value: '5401' }))
    expect(dialog.getByLabelText('Value')).toHaveValue('1.5h')
    fireEvent.change(dialog.getByLabelText('Deadline'), { target: { value: '2027-04-30' } })
    await user.click(dialog.getByRole('button', { name: 'Ask for the change' }))
    await waitFor(() => expect(completed).toHaveLength(1))
    expect(writes).toEqual([{ path: '/api/orgs/acme/units/app/targets', body: { kpi: 'lead-time', value: '5401', by: '2027-04-30' } }])
  })

  it.each(['172800', '2 days', '1h2h', '30m1h', '', 'd', '1.h', '--2d', '2d!'])('refuses %j with the way a duration is written, and sends nothing', async (typed) => {
    const { dialog, user, writes } = show(choosing(KPIS.leadTime))
    if (typed !== '') await user.type(dialog.getByLabelText('Value'), typed)
    await user.type(dialog.getByLabelText('Deadline'), '2027-03-31')
    expect(dialog.getByRole('button', { name: 'Ask for the change' })).toBeDisabled()
    if (typed !== '') {
      expect(dialog.getByText('Write days, hours and minutes, such as 2d, 1.5h, 1h 30m or 45m.')).toBeInTheDocument()
      expect(dialog.getByLabelText('Value')).toHaveAttribute('aria-invalid', 'true')
    }
    fireEvent.submit(screen.getByRole('dialog').querySelector('form') as HTMLFormElement)
    await flush()
    expect(writes).toEqual([])
  })

  it('still reads a number of another KPI as a number', async () => {
    const { dialog, user } = show(choosing(KPIS.leadTime, KPIS.activation))
    expect(dialog.getByLabelText('Value')).toHaveAttribute('inputmode', 'text')
    await user.selectOptions(dialog.getByLabelText('KPI'), 'activation')
    expect(dialog.getByLabelText('Value')).toHaveAttribute('inputmode', 'decimal')
    await user.type(dialog.getByLabelText('Value'), '2d')
    expect(dialog.getByText('Write a number, with a dot and up to 6 digits after it.')).toBeInTheDocument()
  })
})

describe('a sheet for the unit’s own target', () => {
  it('names the KPI, has the value and the day of the target, and offers to remove it', () => {
    const { dialog } = show(editing())
    expect(dialog.queryByLabelText('KPI')).toBeNull()
    expect(dialog.getByText('Activation')).toBeInTheDocument()
    expect(dialog.getByLabelText('Value')).toHaveValue('41.5')
    expect(dialog.getByLabelText('Deadline')).toHaveValue('2027-03-31')
    expect(dialog.getByRole('button', { name: 'Ask for the change' })).toBeDisabled()
    expect(dialog.getByRole('button', { name: 'Remove the target' })).toBeEnabled()
  })

  it('removes the target with the KPI alone', async () => {
    const { dialog, user, writes, completed } = show(editing())
    await user.click(dialog.getByRole('button', { name: 'Remove the target' }))
    await waitFor(() => expect(completed).toHaveLength(1))
    expect(writes).toEqual([{ path: '/api/orgs/acme/units/app/targets/clear', body: { kpi: 'activation' } }])
    expect(completed[0]?.request).toEqual({ kind: 'clear', input: { kpi: 'activation' } })
  })
})

describe('what the form says of a draft', () => {
  const draft = async (mode: SheetMode, value: string) => {
    const shown = show(mode)
    const field = shown.dialog.getByLabelText('Value')
    await shown.user.clear(field)
    if (value !== '') await shown.user.type(field, value)
    return { ...shown, field }
  }

  it('says nothing of an empty value and of a value in form', async () => {
    const empty = await draft(editing(), '')
    expect(empty.field).toHaveAttribute('aria-invalid', 'false')
    expect(empty.field).not.toHaveAttribute('aria-describedby')
    expect(empty.dialog.queryByText(/^Write /)).toBeNull()
  })

  it('says the form of a value that has none, and ties the hint to the field', async () => {
    const { field, dialog } = await draft(editing(), '1,5')
    const hint = dialog.getByText('Write a number, with a dot and up to 6 digits after it.')
    expect(field).toHaveAttribute('aria-invalid', 'true')
    expect(field.getAttribute('aria-describedby')).toBe(hint.id)
    expect(hint.id).not.toBe('')
  })

  it('says the other thing of a value that ends in a zero after the dot', async () => {
    const { dialog } = await draft(editing(), '41.50')
    expect(dialog.getByText('Write 41.5, not 41.50.')).toBeInTheDocument()
    expect(dialog.queryByText('Write a number, with a dot and up to 6 digits after it.')).toBeNull()
  })

  it('says a day is wrong only once the owner has touched it, and marks the field', async () => {
    const { dialog, user } = show(editing())
    const day = dialog.getByLabelText('Deadline')
    expect(day).toHaveAttribute('aria-invalid', 'false')
    await user.clear(day)
    expect(dialog.getByText('Choose a date')).toBeInTheDocument()
    expect(day).toHaveAttribute('aria-invalid', 'true')
    await user.type(day, '2027-05-01')
    expect(dialog.queryByText('Choose a date')).toBeNull()
    expect(day).toHaveAttribute('aria-invalid', 'false')
  })
})

describe('sending by the keyboard, and sending twice', () => {
  const change = async (shown: ReturnType<typeof show>, value: string) => {
    const field = shown.dialog.getByLabelText('Value')
    await shown.user.clear(field)
    await shown.user.type(field, value)
  }

  it('sends when the form is in order and different, and the submit does not leave the page', async () => {
    const shown = show(editing())
    await change(shown, '45')
    expect(fireEvent.submit(shown.form())).toBe(false)
    await waitFor(() => expect(shown.completed).toHaveLength(1))
    expect(shown.writes).toHaveLength(1)
  })

  it('sends nothing for a value out of form', async () => {
    const shown = show(editing())
    await change(shown, '45.50')
    fireEvent.submit(shown.form())
    await flush()
    expect(shown.writes).toEqual([])
  })

  it('sends nothing for the target as it is', async () => {
    const shown = show(editing())
    fireEvent.submit(shown.form())
    await flush()
    expect(shown.writes).toEqual([])
  })

  it('sends nothing, and fails in no way, when there is no KPI to name', async () => {
    const failures: unknown[] = []
    const onError = (event: ErrorEvent) => { event.preventDefault(); failures.push(event.error) }
    window.addEventListener('error', onError)
    const shown = show(choosing())
    await shown.user.type(shown.dialog.getByLabelText('Value'), '3')
    await shown.user.type(shown.dialog.getByLabelText('Deadline'), '2027-05-01')
    expect(shown.dialog.getByRole('button', { name: 'Ask for the change' })).toBeDisabled()
    fireEvent.submit(shown.form())
    await flush()
    window.removeEventListener('error', onError)
    expect(failures).toEqual([])
    expect(shown.writes).toEqual([])
  })

  it('sends a day that differs, or a value that differs, and no other form of the target', async () => {
    const shown = show(editing())
    const day = shown.dialog.getByLabelText('Deadline')
    await shown.user.clear(day)
    await shown.user.type(day, '2027-04-30')
    fireEvent.submit(shown.form())
    await waitFor(() => expect(shown.writes).toHaveLength(1))
    expect(shown.writes[0]?.body).toEqual({ kpi: 'activation', value: '41.5', by: '2027-04-30' })
  })

  it('asks once while the node has not answered, whatever is pressed, and keeps every control still', async () => {
    let answer: () => void = () => undefined
    const wait = new Promise<void>((resolve) => { answer = resolve })
    const shown = show(editing(), { wait })
    await change(shown, '45')
    fireEvent.submit(shown.form())
    await waitFor(() => expect(shown.dialog.getByLabelText('Value')).toBeDisabled())
    fireEvent.submit(shown.form())
    fireEvent.click(shown.dialog.getByRole('button', { name: 'Remove the target' }))
    expect(shown.dialog.getByLabelText('Deadline')).toBeDisabled()
    expect(shown.dialog.getByRole('button', { name: 'Remove the target' })).toBeDisabled()
    expect(shown.dialog.getByRole('button', { name: 'Cancel' })).toBeDisabled()
    expect(shown.writes).toHaveLength(1)
    answer()
    await waitFor(() => expect(shown.completed).toHaveLength(1))
  })

  it.each([[403, 'The node does not allow this.'], [404, 'It is no longer there. Open the page again to check.']])('leaves every control still, and says in our words what the node answered, after a %d', async (status, words) => {
    const shown = show(editing(), { status })
    await change(shown, '45')
    fireEvent.submit(shown.form())
    expect(await shown.dialog.findByRole('alert')).toHaveTextContent(`The target was not changed. ${words}`)
    expect(shown.dialog.getByRole('alert')).not.toHaveTextContent('No.')
    expect(shown.dialog.getByLabelText('Value')).toBeDisabled()
    expect(shown.dialog.getByLabelText('Deadline')).toBeDisabled()
    expect(shown.dialog.getByRole('button', { name: 'Ask for the change' })).toBeDisabled()
    expect(shown.dialog.getByRole('button', { name: 'Remove the target' })).toBeDisabled()
    expect(shown.dialog.getByRole('button', { name: 'Cancel' })).toBeEnabled()
    fireEvent.submit(shown.form())
    await flush()
    expect(shown.writes).toHaveLength(1)
  })

  it('says it in Japanese too, with none of the node’s English, after a 403', async () => {
    const shown = show(editing(), { status: 403, locale: 'ja' })
    const field = shown.dialog.getByLabelText('値')
    await shown.user.clear(field)
    await shown.user.type(field, '45')
    fireEvent.submit(shown.form())
    const alert = await shown.dialog.findByRole('alert')
    expect(alert).toHaveTextContent(/^目標は変更されませんでした。このノードでは、この操作は許されていません。/)
    expect(alert).not.toHaveTextContent('No.')
  })

  it.each([
    [400, 'The node did not accept it: “No.”'],
    [409, 'The node did not accept it: “No.”'],
    [500, 'The node could not answer just now. Try again in a moment.'],
    [503, 'The node could not answer just now. Try again in a moment.'],
  ])('says what the node answered in our words, quoting its sentence only for a 400 and a 409 with no code, and lets the owner ask again, after a %d', async (status, words) => {
    const shown = show(editing(), { status })
    await change(shown, '45')
    fireEvent.submit(shown.form())
    const alert = await shown.dialog.findByRole('alert')
    expect(alert).toHaveTextContent(`The target was not changed. ${words}`)
    if (status !== 400 && status !== 409) expect(alert).not.toHaveTextContent('No.')
    expect(shown.dialog.getByLabelText('Value')).toBeEnabled()
    expect(shown.dialog.getByLabelText('Deadline')).toBeEnabled()
    expect(shown.dialog.getByRole('button', { name: 'Remove the target' })).toBeEnabled()
    fireEvent.submit(shown.form())
    await waitFor(() => expect(shown.writes).toHaveLength(2))
  })
})
