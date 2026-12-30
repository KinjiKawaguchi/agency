import { Suspense } from 'react'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { focusManager } from '@tanstack/react-query'
import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { ApiProvider } from '@/api/context'
import { I18nProvider } from '@/i18n'
import { chartOf } from '@/mock/features/chart'
import { renderApp } from '@/test/render'
import { createTargetNode, type TargetNodeOptions } from '@/test/targetNode'
import GoalTab from './GoalTab'

// The owner sets, changes and takes out a unit's target on the 目標 tab (#1897): who is offered it, what is sent, and what the screen says for each answer of the node. The
// held change is drawn as waiting and never as made; the chart shows only the signed version.

beforeEach(() => vi.setSystemTime(new Date('2026-11-24T12:00:00Z')))
afterEach(() => vi.useRealTimers())

const open = (options: TargetNodeOptions = {}, locale: 'en' | 'ja' = 'en', unit = 'app') => {
  const target = createTargetNode(options)
  const { history } = renderApp({ path: `/org/acme/${unit}?tab=goal`, locale, node: target.node, client: target.client, enrolled: true })
  return { ...target, history }
}
/** The tab alone, for a viewer the page itself does not open for (a hosted member, an identity the node refuses). */
const openTab = (options: TargetNodeOptions) => {
  const target = createTargetNode(options)
  const chart = chartOf('acme', 'goals')
  if (chart === undefined) throw new Error('the goals chart is part of the mock node')
  const queries = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  render(<I18nProvider initial="en"><ApiProvider client={target.client}><QueryClientProvider client={queries}><Suspense fallback="Reading"><GoalTab org="acme" chart={chart} unit="app" /></Suspense></QueryClientProvider></ApiProvider></I18nProvider>)
  return target
}
const HELD = /A change of the target for Activation to 45% by Mar 31, 2027 waits for the root key's signature\. Until it is signed, the target stays 41\.5%\./
const IN_INBOX = 'It is listed in the inbox.'
const waitingLines = () => screen.queryAllByRole('status').filter((one) => /waits for the root key's signature|組織の鍵の署名を待っています/.test(one.textContent ?? ''))
/** The window comes back, which reads again what the page keeps (the identity is read every 30 seconds otherwise). */
const comeBack = async () => {
  try {
    await act(async () => { focusManager.setFocused(false); focusManager.setFocused(true) })
  } finally {
    focusManager.setFocused(undefined)
  }
}
/** The one line that says a change waits (the page has other regions of role status, the toasts). */
const waitingLine = () => waitFor(() => { const lines = waitingLines(); expect(lines).toHaveLength(1); return lines[0] as HTMLElement }, { timeout: 5000 })
const card = async (name: string) => within(await screen.findByRole('article', { name }, { timeout: 5000 }))
const settle = async (target: { reads: { about: number } }) => {
  // The tab draws once the page's reads are in, and the controls of an owner come after the reads of /api/me and /api/about, which a refused identity ends too.
  await screen.findByRole('article', { name: 'Activation' }, { timeout: 5000 })
  await waitFor(() => expect(target.reads.about).toBeGreaterThan(0))
  await act(async () => { await new Promise((resolve) => setTimeout(resolve, 400)) })
}
const asking = async (name: string | RegExp) => {
  const user = userEvent.setup()
  await user.click(await screen.findByRole('button', { name }, { timeout: 5000 }))
  const dialog = await screen.findByRole('dialog')
  return { user, dialog: within(dialog) }
}
const fill = async (user: ReturnType<typeof userEvent.setup>, dialog: ReturnType<typeof within>, value: string, by: string, locale: 'en' | 'ja' = 'en') => {
  const field = dialog.getByLabelText(locale === 'en' ? 'Value' : '値')
  await user.clear(field)
  if (value !== '') await user.type(field, value)
  const day = dialog.getByLabelText(locale === 'en' ? 'Deadline' : '期限')
  await user.clear(day)
  if (by !== '') await user.type(day, by)
}
/** A target for a number the unit has none for: the dialog, the number's card, and then its two fields. */
const adding = async (number: string, button = 'Add a target') => {
  const user = userEvent.setup()
  await user.click(await screen.findByRole('button', { name: button }, { timeout: 5000 }))
  const dialog = within(await screen.findByRole('dialog', {}, { timeout: 5000 }))
  await user.click(await dialog.findByRole('button', { name: new RegExp(`^${number}`) }, { timeout: 5000 }))
  return { user, dialog }
}
const fillNew = async (user: ReturnType<typeof userEvent.setup>, dialog: ReturnType<typeof within>, value: string, by: string, locale: 'en' | 'ja' = 'en') => {
  const field = dialog.getByLabelText(locale === 'en' ? 'Target' : '目標')
  await user.clear(field)
  if (value !== '') await user.type(field, value)
  const day = dialog.getByLabelText(locale === 'en' ? 'Deadline' : '期限')
  await user.clear(day)
  if (by !== '') await user.type(day, by)
}
/** The numbers the dialog offers, by their names. */
const offered = (dialog: ReturnType<typeof within>) => dialog.getAllByRole('listitem').map((one: HTMLElement) => one.querySelector('button > span')?.textContent)

beforeAll(() => {
  // jsdom has no native dialog methods; the browser suite checks focus and Escape.
  Object.defineProperty(HTMLDialogElement.prototype, 'showModal', { configurable: true, value: function (this: HTMLDialogElement) { this.setAttribute('open', '') } })
  Object.defineProperty(HTMLDialogElement.prototype, 'close', { configurable: true, value: function (this: HTMLDialogElement) { this.removeAttribute('open') } })
})
afterAll(() => {
  Reflect.deleteProperty(HTMLDialogElement.prototype, 'showModal')
  Reflect.deleteProperty(HTMLDialogElement.prototype, 'close')
})

describe('who is offered a change of a target', () => {
  it.each([
    { name: 'a hosted member', options: { guest: true } },
    { name: 'an owner whose org has its root key on another node', options: { notRoot: true } },
    { name: 'a node that does not list targetChanges', options: { capability: false } },
    { name: 'an identity the node refuses (403)', options: { meStatus: 403 } },
    { name: 'an identity the node does not know (404)', options: { meStatus: 404 } },
  ])('offers no action to $name, and sends nothing (#1897)', async ({ options }) => {
    // Skipped until the controls exist: an absence asserted before the screen asks anything proves nothing.
    const target = openTab(options)
    await screen.findByRole('article', { name: 'Activation' }, { timeout: 5000 })
    await waitFor(() => expect(target.reads.about).toBeGreaterThan(0))
    await act(async () => { await new Promise((resolve) => setTimeout(resolve, 400)) })
    expect(screen.queryByRole('button', { name: /^(Add a target$|Edit target for )/ })).toBeNull()
    expect(target.writes).toEqual([])
  })

  it('offers the owner of the root’s node, toward a node that lists targetChanges, a button in the tab head and one on a card that has the unit’s own target (#1897)', async () => {
    open()
    const activation = await card('Activation')
    expect(await screen.findByRole('button', { name: 'Add a target' })).toBeInTheDocument()
    expect(activation.getByRole('button', { name: /^Edit target for / })).toBeInTheDocument()
  })

  it('offers no action on a card that shows only the target of a unit above, which is a reference and not the unit’s own (#1897)', async () => {
    const target = open({}, 'en', 'web')
    expect(await screen.findAllByText(/^Upper unit \(/, {}, { timeout: 5000 })).not.toHaveLength(0)
    await settle(target)
    expect(screen.queryByRole('button', { name: /^Edit target for / })).toBeNull()
  })
})

describe('setting, changing and taking out a target', () => {
  it('sends the target of a KPI the unit has none for, as the node takes it, and nothing before the form is in order (#1897)', async () => {
    const target = open()
    const { user, dialog } = await adding('Satisfaction')
    expect(dialog.getByRole('button', { name: 'Save' })).toBeDisabled()
    await fillNew(user, dialog, '4.5', '2027-06-30')
    await user.click(dialog.getByRole('button', { name: 'Save' }))
    await waitFor(() => expect(target.writes).toHaveLength(1))
    expect(target.writes[0]).toEqual({ path: '/api/orgs/acme/units/app/targets', body: { kpi: 'satisfaction', value: '4.5', by: '2027-06-30' }, token: expect.any(String) })
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull())
  })

  it('asks once for a new target while the node has not answered, and keeps its buttons still (#5743)', async () => {
    let answer: () => void = () => undefined
    const wait = new Promise<void>((resolve) => { answer = resolve })
    const target = open({ wait })
    const { user, dialog } = await adding('Satisfaction')
    await fillNew(user, dialog, '4.5', '2027-06-30')
    const save = dialog.getByRole('button', { name: 'Save' })
    await user.click(save)
    await waitFor(() => expect(save).toBeDisabled())
    await user.click(save)
    expect(dialog.getByRole('button', { name: 'Close' })).toBeDisabled()
    expect(dialog.getByRole('button', { name: 'Choose another number' })).toBeDisabled()
    expect(dialog.getByLabelText('Target')).toBeDisabled()
    answer()
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull())
    expect(target.writes).toHaveLength(1)
  })

  it('closes on Escape while the node has not answered, and still takes the answer (#5743)', async () => {
    let answer: () => void = () => undefined
    const wait = new Promise<void>((resolve) => { answer = resolve })
    const target = open({ wait })
    const { user, dialog } = await adding('Satisfaction')
    await fillNew(user, dialog, '4.5', '2027-06-30')
    await user.click(dialog.getByRole('button', { name: 'Save' }))
    await waitFor(() => expect(target.writes).toHaveLength(1))
    // Escape is the dialog's `cancel`, which jsdom does not make of the key.
    fireEvent(screen.getByRole('dialog'), new Event('cancel', { cancelable: true }))
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull())
    expect(waitingLines()).toHaveLength(0)
    answer()
    await waitFor(() => expect(waitingLines()).toHaveLength(1))
    expect(target.writes).toHaveLength(1)
  })

  it('closes on Close and on Escape with nothing sent, and gives the focus back to the button that opened it (#5743)', async () => {
    const target = open()
    const user = userEvent.setup()
    const add = await screen.findByRole('button', { name: 'Add a target' }, { timeout: 5000 })
    await user.click(add)
    await user.click(within(await screen.findByRole('dialog')).getByRole('button', { name: 'Close' }))
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull())
    await waitFor(() => expect(add).toHaveFocus())
    await user.click(add)
    fireEvent(await screen.findByRole('dialog'), new Event('cancel', { cancelable: true }))
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull())
    expect(target.writes).toEqual([])
  })

  it('goes back to the numbers, and forgets what the node answered for the one left (#5743)', async () => {
    open({ answer: { status: 403, error: 'No.' } })
    const { user, dialog } = await adding('Satisfaction')
    await fillNew(user, dialog, '4.5', '2027-06-30')
    await user.click(dialog.getByRole('button', { name: 'Save' }))
    expect(await dialog.findByRole('alert')).toHaveTextContent('The target was not changed. The node does not allow this.')
    expect(dialog.getByRole('button', { name: 'Save' })).toBeDisabled()
    await user.click(dialog.getByRole('button', { name: 'Choose another number' }))
    await user.click(dialog.getByRole('button', { name: /^Monthly revenue/ }))
    expect(dialog.queryByRole('alert')).toBeNull()
    expect(dialog.getByLabelText('Target')).toBeEnabled()
    expect(dialog.getByLabelText('Target')).toHaveValue('')
  })

  it('opens the unit’s own target with its value and day, and asks for the change only when one of them is different (#1897)', async () => {
    const target = open()
    const { user, dialog } = await asking('Edit target for Activation')
    expect(dialog.getByLabelText('Value')).toHaveValue('41.5')
    expect(dialog.getByLabelText('Deadline')).toHaveValue('2027-03-31')
    expect(dialog.getByRole('button', { name: 'Ask for the change' })).toBeDisabled()
    await fill(user, dialog, '45', '2027-03-31')
    await user.click(dialog.getByRole('button', { name: 'Ask for the change' }))
    await waitFor(() => expect(target.writes).toHaveLength(1))
    expect(target.writes[0]?.body).toEqual({ kpi: 'activation', value: '45', by: '2027-03-31' })
  })

  it('removes a target with the KPI alone, and offers it only where the unit has a target (#1897)', async () => {
    const target = open()
    const { user, dialog } = await asking('Edit target for Activation')
    await user.click(dialog.getByRole('button', { name: 'Remove the target' }))
    await waitFor(() => expect(target.writes).toHaveLength(1))
    expect(target.writes[0]).toEqual({ path: '/api/orgs/acme/units/app/targets/clear', body: { kpi: 'activation' }, token: expect.any(String) })
  })

  it('has no way to remove a target where one is set for a KPI the unit has none for (#1897)', async () => {
    open()
    const { dialog } = await adding('Satisfaction')
    expect(dialog.queryByRole('button', { name: 'Remove the target' })).toBeNull()
  })

  it('asks once, however many times the button is pressed while the node has not answered (#1897)', async () => {
    let answer: () => void = () => undefined
    const wait = new Promise<void>((resolve) => { answer = resolve })
    const target = open({ wait })
    const { user, dialog } = await asking('Edit target for Activation')
    await fill(user, dialog, '45', '2027-03-31')
    const send = dialog.getByRole('button', { name: 'Ask for the change' })
    await user.click(send)
    await waitFor(() => expect(send).toBeDisabled())
    await user.click(send)
    expect(dialog.getByLabelText('Value')).toBeDisabled()
    answer()
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull())
    expect(target.writes).toHaveLength(1)
  })
})

describe('the value and the day', () => {
  it.each(['41.5', '0', '-3', '7', '0.000001', '123456789012345', '123456789012345.123456', '1.1'])('takes %s as a value (#1897)', async (value) => {
    open()
    const { user, dialog } = await asking('Edit target for Activation')
    await fill(user, dialog, value, '2027-03-31')
    if (value === '41.5') await fill(user, dialog, value, '2027-04-30')
    expect(dialog.getByRole('button', { name: 'Ask for the change' })).toBeEnabled()
    expect(dialog.queryByText(/^Write /)).toBeNull()
  })

  it.each(['', ' ', '41.50', '5.0', '01', '00', '1.', '.5', '-0', '-0.0', '1e3', '1,5', '+3', '1 000', 'NaN', 'Infinity', '1234567890123456', '0.0000001', '12.1234567'])('refuses %j as a value, says the form, and sends nothing (#1897)', async (value) => {
    const target = open()
    const { user, dialog } = await asking('Edit target for Activation')
    await fill(user, dialog, value, '2027-04-30')
    expect(dialog.getByRole('button', { name: 'Ask for the change' })).toBeDisabled()
    if (value.trim() !== '') expect(dialog.getByText(/^Write /)).toBeInTheDocument()
    expect(target.writes).toEqual([])
  })

  it.each(['', '2027-02-30', '2027-02-29', '2027-04-31', '2100-02-29', '2027-13-01', '2027-3-1', '27-03-31', '2027/03/31'])('refuses %j as a day, and sends nothing (#1897)', async (by) => {
    const target = open()
    const { user, dialog } = await asking('Edit target for Activation')
    await fill(user, dialog, '45', by)
    expect(dialog.getByRole('button', { name: 'Ask for the change' })).toBeDisabled()
    expect(dialog.getByText('Choose a date')).toBeInTheDocument()
    expect(target.writes).toEqual([])
  })

  it.each(['2028-02-29', '2000-02-29', '2027-04-30', '2027-12-31'])('takes %s, a day of the calendar: a leap day in a leap year (and in a year of four centuries), the last day of a month (#1897)', async (by) => {
    const target = open()
    const { user, dialog } = await asking('Edit target for Activation')
    await fill(user, dialog, '45', by)
    expect(dialog.getByRole('button', { name: 'Ask for the change' })).toBeEnabled()
    expect(dialog.queryByText('Choose a date')).toBeNull()
    expect(target.writes).toEqual([])
  })

  it('takes a day that is past, since a target that was missed is still the org’s statement (#1897)', async () => {
    open()
    const { user, dialog } = await asking('Edit target for Activation')
    await fill(user, dialog, '45', '2020-01-01')
    expect(dialog.getByRole('button', { name: 'Ask for the change' })).toBeEnabled()
  })
})

describe('the held change', () => {
  it('says it waits for the root key’s signature and for what, keeps the signed target, points at the inbox, and never draws the asked target as made (#1897)', async () => {
    const target = open()
    const { user, dialog } = await asking('Edit target for Activation')
    await fill(user, dialog, '45', '2027-03-31')
    await user.click(dialog.getByRole('button', { name: 'Ask for the change' }))
    const waiting = await waitingLine()
    expect(waiting).toHaveTextContent(HELD)
    expect(waiting).toHaveTextContent(IN_INBOX)
    expect(screen.queryByRole('dialog')).toBeNull()
    const activation = await card('Activation')
    expect(activation.getByText('Target 41.5%, by Mar 31, 2027')).toBeInTheDocument()
    expect(activation.queryByText(/Target 45%/)).toBeNull()
    expect(target.targetsOf('app')).toEqual([{ kpi: 'activation', value: '41.5', by: '2027-03-31' }])
  })

  it('disables Edit of the card while a change for its KPI waits, and has it point at the line that says why (#1897)', async () => {
    open()
    const { user, dialog } = await asking('Edit target for Activation')
    await fill(user, dialog, '45', '2027-03-31')
    await user.click(dialog.getByRole('button', { name: 'Ask for the change' }))
    const waiting = await waitingLine()
    const edit = (await card('Activation')).getByRole('button', { name: /^Edit target for / })
    expect(edit).toBeDisabled()
    expect(waiting.id).not.toBe('')
    expect(edit.getAttribute('aria-describedby')).toContain(waiting.id)
  })

  it('keeps saying it waits after a reload, from the held changes of /api/me, for this unit’s target kinds only (#1897)', async () => {
    open({
      held: [
        { id: 'a', org: 'acme', kind: 'setTarget', member: 'alice', unit: 'app', kpi: 'activation', value: '45', by: '2027-03-31', what: 'x', receivedAt: '2026-11-24T11:00:00Z' },
        { id: 'b', org: 'acme', kind: 'setTarget', member: 'alice', unit: 'dev', kpi: 'lead-time', value: '100', by: '2027-03-31', what: 'x', receivedAt: '2026-11-24T11:00:00Z' },
        { id: 'c', org: 'acme', kind: 'setUnitBudget', member: 'alice', unit: 'app', what: 'x', receivedAt: '2026-11-24T11:00:00Z' },
      ],
    })
    const activation = await card('Activation')
    await waitFor(() => expect(waitingLines()).toHaveLength(1))
    expect(waitingLines()[0]).toHaveTextContent(HELD)
    expect(activation.getByRole('button', { name: /^Edit target for / })).toBeDisabled()
  })

  it('keeps saying a removal waits after a reload, from a held clearTarget of /api/me, and the card cannot ask again (#1897)', async () => {
    open({ held: [{ id: 'a', org: 'acme', kind: 'clearTarget', member: 'alice', unit: 'app', kpi: 'activation', what: 'x', receivedAt: '2026-11-24T11:00:00Z' }] })
    const activation = await card('Activation')
    const waiting = await waitingLine()
    expect(waiting).toHaveTextContent(/Activation/)
    expect(waiting).toHaveTextContent(/waits for the root key's signature/)
    expect(waiting).toHaveTextContent(IN_INBOX)
    expect(waiting).not.toHaveTextContent(/A change of the target/)
    expect(activation.getByRole('button', { name: /^Edit target for / })).toBeDisabled()
    expect(activation.getByText('Target 41.5%, by Mar 31, 2027')).toBeInTheDocument()
  })

  it('says a target for a KPI the unit has none for will not be there until it is signed (#1897)', async () => {
    open()
    const { user, dialog } = await adding('Satisfaction')
    await fillNew(user, dialog, '4.5', '2027-06-30')
    await user.click(dialog.getByRole('button', { name: 'Save' }))
    const waiting = await waitingLine()
    expect(waiting).toHaveTextContent(/target for Satisfaction/)
    expect(waiting).toHaveTextContent(/this unit has no target/)
  })

  it('says a target is being removed while the change that removes it is held, and still shows the signed target (#1897)', async () => {
    open()
    const { user, dialog } = await asking('Edit target for Activation')
    await user.click(dialog.getByRole('button', { name: 'Remove the target' }))
    const waiting = await waitingLine()
    expect(waiting).toHaveTextContent(/Activation/)
    expect(waiting).toHaveTextContent(/waits for the root key's signature/)
    expect(waiting).toHaveTextContent(IN_INBOX)
    expect((await card('Activation')).getByText('Target 41.5%, by Mar 31, 2027')).toBeInTheDocument()
  })

  it('shows the signed version when /api/me no longer lists the change and the chart has it, and the line goes (#1897)', async () => {
    const target = open()
    const { user, dialog } = await asking('Edit target for Activation')
    await fill(user, dialog, '45', '2027-03-31')
    await user.click(dialog.getByRole('button', { name: 'Ask for the change' }))
    await waitingLine()
    await act(async () => { target.sign() })
    await comeBack()
    await waitFor(async () => expect((await card('Activation')).getByText('Target 45%, by Mar 31, 2027')).toBeInTheDocument(), { timeout: 15000 })
    await waitFor(() => expect(waitingLines()).toHaveLength(0))
  })

  it('ends the line when /api/me no longer lists a change the owner rejected or let lapse, after one read of the chart, whatever it shows (#1897)', async () => {
    const target = open()
    const { user, dialog } = await asking('Edit target for Activation')
    await fill(user, dialog, '45', '2027-03-31')
    await user.click(dialog.getByRole('button', { name: 'Ask for the change' }))
    await waitingLine()
    const before = target.reads.chart
    await act(async () => { target.drop() })
    await comeBack()
    await waitFor(() => expect(waitingLines()).toHaveLength(0), { timeout: 15000 })
    expect((await card('Activation')).getByText('Target 41.5%, by Mar 31, 2027')).toBeInTheDocument()
    expect(target.reads.chart, 'the chart is read once when the change is gone, to show what it says').toBe(before + 1)
    expect((await card('Activation')).getByRole('button', { name: /^Edit target for / })).toBeEnabled()
  })
})

describe('what the screen says of the other answers', () => {
  it('says nothing of waiting when the root key signed at once, and reads the chart again to show what it says (#1897)', async () => {
    const target = open({ answer: 'signed' })
    const { user, dialog } = await asking('Edit target for Activation')
    const before = target.reads.chart
    await fill(user, dialog, '45', '2027-03-31')
    await user.click(dialog.getByRole('button', { name: 'Ask for the change' }))
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull())
    expect((await card('Activation')).getByText('Target 45%, by Mar 31, 2027')).toBeInTheDocument()
    expect(waitingLines()).toHaveLength(0)
    expect(target.reads.chart).toBeGreaterThan(before)
  })

  it.each([
    { status: 409, reason: 'The unit already has this target.', words: 'The node did not accept it: “The unit already has this target.”' },
    { status: 400, reason: 'The deadline is not a day.', words: 'The node did not accept it: “The deadline is not a day.”' },
    { status: 503, reason: 'busy', words: 'The node could not answer just now. Try again in a moment.' },
  ])('$status: says in our words what the node answered in the sheet, its sentence only for a 400 and a 409 with no code, keeps the draft and the controls, and says nothing was made (#1897)', async ({ status, reason, words }) => {
    const target = open({ answer: { status, error: reason } })
    const { user, dialog } = await asking('Edit target for Activation')
    await fill(user, dialog, '45', '2027-03-31')
    await user.click(dialog.getByRole('button', { name: 'Ask for the change' }))
    expect(await screen.findByRole('alert')).toHaveTextContent(`The target was not changed. ${words}`)
    if (status === 503) expect(screen.getByRole('alert')).not.toHaveTextContent(reason)
    expect(dialog.getByLabelText('Value')).toHaveValue('45')
    expect(dialog.getByRole('button', { name: 'Ask for the change' })).toBeEnabled()
    expect(waitingLines()).toHaveLength(0)
    expect(target.targetsOf('app')).toEqual([{ kpi: 'activation', value: '41.5', by: '2027-03-31' }])
  }, 20000)

  it('409 with a code: says the reason of the code in our words and leaves the node’s sentence out (#3052)', async () => {
    open({ answer: { status: 409, error: 'the unit already has this target (node text)', code: 'targetExists' } })
    const { user, dialog } = await asking('Edit target for Activation')
    await fill(user, dialog, '45', '2027-03-31')
    await user.click(dialog.getByRole('button', { name: 'Ask for the change' }))
    expect(await screen.findByRole('alert')).toHaveTextContent('The target was not changed. The unit already has that target.')
    expect(screen.getByRole('alert')).not.toHaveTextContent('node text')
  }, 20000)

  it.each([
    [403, 'The node does not allow this.'],
    [404, 'It is no longer there. Open the page again to check.'],
  ])('%d: says what the node answered in our words, and disables the controls, which are never disabled without it (#1897)', async (status, words) => {
    const target = open({ answer: { status, error: 'Not yours to change.' } })
    const { user, dialog } = await asking('Edit target for Activation')
    await fill(user, dialog, '45', '2027-03-31')
    await user.click(dialog.getByRole('button', { name: 'Ask for the change' }))
    expect(await screen.findByRole('alert')).toHaveTextContent(`The target was not changed. ${words}`)
    expect(screen.getByRole('alert')).not.toHaveTextContent('Not yours')
    expect(dialog.getByRole('button', { name: 'Ask for the change' })).toBeDisabled()
    expect(dialog.getByRole('button', { name: 'Remove the target' })).toBeDisabled()
    expect(dialog.getByLabelText('Value')).toBeDisabled()
    expect(target.writes).toHaveLength(1)
  })

  it('says a request that did not reach the node failed, with the page’s own failure words, and nothing was made (#1897)', async () => {
    open({ answer: new TypeError('Failed to fetch') })
    const { user, dialog } = await asking('Edit target for Activation')
    await fill(user, dialog, '45', '2027-03-31')
    await user.click(dialog.getByRole('button', { name: 'Ask for the change' }))
    expect(await screen.findByRole('alert')).toBeInTheDocument()
    expect(waitingLines()).toHaveLength(0)
    expect(dialog.getByRole('button', { name: 'Ask for the change' })).toBeEnabled()
  })
})

describe('the KPI choice, from the definition', () => {
  it('is not drawn while the definition is read: no disabled button, no empty choice (#1897)', async () => {
    let answer: () => void = () => undefined
    const definitionWait = new Promise<void>((resolve) => { answer = resolve })
    const target = open({ definitionWait })
    await settle(target)
    expect(screen.queryByRole('button', { name: 'Add a target' })).toBeNull()
    answer()
    expect(await screen.findByRole('button', { name: 'Add a target' })).toBeEnabled()
  })

  it.each([{ name: 'lists no KPI', kpis: 'none' as const }, { name: 'lists only the KPI the unit has a target for', kpis: 'activation' as const }])('is not drawn when the definition $name (#1897)', async ({ kpis }) => {
    const target = open({ kpis })
    await settle(target)
    expect(screen.queryByRole('button', { name: 'Add a target' })).toBeNull()
    expect((await card('Activation')).getByRole('button', { name: /^Edit target for / })).toBeInTheDocument()
  })

  it('offers the KPIs of the definition, not only those the chart names, and leaves out those the unit has a target for, which have Edit (#1897)', async () => {
    open()
    const user = userEvent.setup()
    await user.click(await screen.findByRole('button', { name: 'Add a target' }, { timeout: 5000 }))
    const dialog = within(await screen.findByRole('dialog'))
    await dialog.findAllByRole('listitem')
    expect(offered(dialog)).toEqual(['Monthly revenue', 'Lead time of a feature', 'Satisfaction'])
    // A node that does not list `kpiSources` is not asked where the numbers come from, and they stand under no heading.
    expect(dialog.queryByRole('heading', { level: 4 })).toBeNull()
  })

  it('stands the numbers under where each comes from: a plugin by its name, and the ones entered by hand (#5743)', async () => {
    open({ linked: true })
    const user = userEvent.setup()
    await user.click(await screen.findByRole('button', { name: 'Add a target' }, { timeout: 5000 }))
    const dialog = within(await screen.findByRole('dialog'))
    await waitFor(() => expect(dialog.getAllByRole('heading', { level: 4 }).map((one: HTMLElement) => one.textContent)).toEqual(['Uptime', 'Entered by hand']), { timeout: 5000 })
    expect(offered(dialog)).toEqual(['Lead time of a feature', 'Monthly revenue', 'Satisfaction'])
  })

  it('keeps the numbers to choose, and says so, when where they come from cannot be read (#5743)', async () => {
    // The stand-in node lists `kpiSources` and serves no plugin list, so the plugin of a number cannot be named.
    open({ linked: 'unnamed' })
    const user = userEvent.setup()
    await user.click(await screen.findByRole('button', { name: 'Add a target' }, { timeout: 5000 }))
    const dialog = within(await screen.findByRole('dialog'))
    expect(await dialog.findByText('Which plugin each number comes from could not be read.', {}, { timeout: 5000 })).toBeInTheDocument()
    expect(offered(dialog)).toEqual(['Monthly revenue', 'Lead time of a feature', 'Satisfaction'])
    expect(dialog.queryByRole('heading', { level: 4 })).toBeNull()
  })

  it.each([
    ['Monthly revenue', 'JPY or more'],
    ['Satisfaction', '× or more'],
    ['Lead time of a feature', 'or less'],
  ])('says beside the field of %s which way is better, with its unit: %s (#5743)', async (number, after) => {
    open()
    const { dialog } = await adding(number)
    expect(dialog.getByText(after)).toBeInTheDocument()
  })

  it('takes a duration as it is typed for a new target, and asks in seconds (#5743)', async () => {
    const target = open()
    const { user, dialog } = await adding('Lead time of a feature')
    expect(dialog.getByLabelText('Target')).toHaveAttribute('inputmode', 'text')
    expect(dialog.getByLabelText('Target')).toHaveAttribute('placeholder', 'such as 2d, 1.5h, 45m')
    expect(dialog.getByLabelText('Target')).toBeRequired()
    expect(dialog.getByLabelText('Deadline')).toBeRequired()
    await fillNew(user, dialog, '1d 12h', '2027-03-31')
    await user.click(dialog.getByRole('button', { name: 'Save' }))
    await waitFor(() => expect(target.writes).toHaveLength(1))
    expect(target.writes[0]?.body).toEqual({ kpi: 'lead-time', value: '129600', by: '2027-03-31' })
  })

  it.each(['172800', '2 days', '1h2h', 'd', '1.h', '--2d', '2d!'])('refuses %j as a duration of a new target, with the way one is written (#5743)', async (typed) => {
    const target = open()
    const { user, dialog } = await adding('Lead time of a feature')
    await fillNew(user, dialog, typed, '2027-03-31')
    expect(dialog.getByRole('button', { name: 'Save' })).toBeDisabled()
    expect(dialog.getByText('Write days, hours and minutes, such as 2d, 1.5h, 1h 30m or 45m.')).toBeInTheDocument()
    expect(target.writes).toEqual([])
  })

  it('has the deadline of a new target filled with the last day of the month three months from today, to change (#5743)', async () => {
    vi.useFakeTimers({ toFake: ['Date'], now: new Date(2026, 10, 24, 12) })
    try {
      open()
      const { dialog } = await adding('Satisfaction')
      expect(dialog.getByLabelText('Deadline')).toHaveValue('2027-02-28')
    } finally {
      vi.useRealTimers()
    }
  })

  it('begins the tab of a unit with no target with the numbers themselves, and starts over once one is sent (#5743)', async () => {
    const target = open({ unset: true })
    const user = userEvent.setup()
    expect(await screen.findByRole('heading', { name: 'Set a target' }, { timeout: 5000 })).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Add a target' })).toBeNull()
    await user.click(await screen.findByRole('button', { name: /^Satisfaction/ }))
    await user.type(screen.getByLabelText('Target'), '4.5')
    await user.click(screen.getByRole('button', { name: 'Save' }))
    await waitFor(() => expect(target.writes).toHaveLength(1))
    expect(await waitingLine()).toHaveTextContent(/target for Satisfaction/)
    // The number that waits for the signature is no longer a choice, and the others are.
    expect(await screen.findByRole('button', { name: /^Activation/ })).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /^Satisfaction/ })).toBeNull()
    expect(screen.queryByRole('button', { name: 'Save' })).toBeNull()
  })

  it('starts no unit this way while the node could not say what rules it keeps to (#5743)', async () => {
    open({ unset: true, panels: 'unreadable' })
    expect(await screen.findByRole('heading', { name: 'This unit has no targets yet' }, { timeout: 5000 })).toBeInTheDocument()
    expect(await screen.findByRole('button', { name: 'Add a target' })).toBeInTheDocument()
    expect(screen.queryByRole('heading', { name: 'Set a target' })).toBeNull()
  })

  it('keeps an open dialog and what is typed in it when the unit turns out to keep to no rules, and starts it that way once closed (#5743)', async () => {
    let answer: () => void = () => undefined
    const panelsRead = new Promise<void>((resolve) => { answer = resolve })
    open({ unset: true, panels: panelsRead })
    const { user, dialog } = await adding('Satisfaction')
    await user.type(dialog.getByLabelText('Target'), '4.5')
    expect(screen.queryByRole('heading', { name: 'This unit has no targets yet' })).toBeNull()
    await act(async () => { answer() })
    // The words of a tab with no target come with the answer, so the tab has heard it.
    expect(await screen.findByRole('heading', { name: 'This unit has no targets yet' })).toBeInTheDocument()
    expect(dialog.getByLabelText('Target')).toHaveValue('4.5')
    await user.click(dialog.getByRole('button', { name: 'Close' }))
    expect(await screen.findByRole('heading', { name: 'Set a target' })).toBeInTheDocument()
  })

  it('keeps the start and what is typed in it when a later read of the plugins fails (#5743)', async () => {
    const target = open({ unset: true, panels: 'read' })
    const user = userEvent.setup()
    await user.click(await screen.findByRole('button', { name: /^Satisfaction/ }, { timeout: 5000 }))
    await user.type(screen.getByLabelText('Target'), '4.5')
    target.setPanels('failing')
    await comeBack()
    // The plugins' own part says so once every try has failed.
    expect(await screen.findByText('Cannot be read', {}, { timeout: 15_000 })).toBeInTheDocument()
    expect(screen.getByRole('heading', { name: 'Set a target' })).toBeInTheDocument()
    expect(screen.getByLabelText('Target')).toHaveValue('4.5')
  }, 30_000)

  it('gives up the start once the node says the unit keeps to rules, also when a read fails afterwards (#5743)', async () => {
    const target = open({ unset: true, panels: 'read' })
    expect(await screen.findByRole('heading', { name: 'Set a target' }, { timeout: 5000 })).toBeInTheDocument()
    target.setPanels('rules')
    await comeBack()
    expect(await screen.findByText('This unit’s goal is not to raise a number but to keep the rules of its plugins.', {}, { timeout: 5000 })).toBeInTheDocument()
    expect(screen.queryByRole('heading', { name: 'Set a target' })).toBeNull()
    target.setPanels('failing')
    await comeBack()
    expect(await screen.findByText('Cannot be read', {}, { timeout: 15_000 })).toBeInTheDocument()
    expect(screen.queryByRole('heading', { name: 'Set a target' })).toBeNull()
  }, 30_000)

  it('does not open the dialog by itself again after another unit was looked at (#5743)', async () => {
    const target = open()
    const user = userEvent.setup()
    await user.click(await screen.findByRole('button', { name: 'Add a target' }, { timeout: 5000 }))
    expect(await screen.findByRole('dialog', {}, { timeout: 5000 })).toBeInTheDocument()
    act(() => target.history.push('/org/acme/product?tab=goal'))
    expect(await screen.findByRole('heading', { name: 'Product' }, { timeout: 5000 })).toBeInTheDocument()
    expect(screen.queryByRole('dialog')).toBeNull()
    act(() => target.history.push('/org/acme/app?tab=goal'))
    expect(await screen.findByRole('heading', { name: 'App' }, { timeout: 5000 })).toBeInTheDocument()
    await act(async () => { await new Promise((resolve) => setTimeout(resolve, 300)) })
    expect(screen.getByRole('button', { name: 'Add a target' })).toBeInTheDocument()
    expect(screen.queryByRole('dialog')).toBeNull()
  })

  it('does not open the dialog by itself again once a number can be chosen again (#5743)', async () => {
    const target = open()
    const user = userEvent.setup()
    await user.click(await screen.findByRole('button', { name: 'Add a target' }, { timeout: 5000 }))
    expect(await screen.findByRole('dialog', {}, { timeout: 5000 })).toBeInTheDocument()
    for (const kpi of ['revenue', 'lead-time', 'satisfaction']) target.hold(kpi)
    // What `/api/me` answered first stands for a few seconds, so the viewer comes back until it is read again.
    await waitFor(async () => {
      await comeBack()
      expect(screen.queryByRole('dialog')).toBeNull()
    }, { timeout: 15_000 })
    target.drop()
    await comeBack()
    expect(await screen.findByRole('button', { name: 'Add a target' }, { timeout: 5000 })).toBeInTheDocument()
    await act(async () => { await new Promise((resolve) => setTimeout(resolve, 300)) })
    expect(screen.queryByRole('dialog')).toBeNull()
  }, 30_000)

  it('keeps the words of a tab with no target where there is no number to set one for (#5743)', async () => {
    open({ unset: true, kpis: 'none' })
    expect(await screen.findByRole('heading', { name: 'This unit has no targets yet' }, { timeout: 5000 })).toBeInTheDocument()
    expect(screen.queryByRole('heading', { name: 'Set a target' })).toBeNull()
  })

  it('shows the unit of the KPI beside the value, as the definition gives it, and none for a KPI that gives none (#1897)', async () => {
    open({ kpis: 'noUnit' })
    const { user, dialog } = await asking('Edit target for Activation')
    expect(dialog.getByText('%')).toBeInTheDocument()
    await user.click(dialog.getByRole('button', { name: 'Cancel' }))
    const second = await adding('Satisfaction')
    expect(second.dialog.getByText('or more')).toBeInTheDocument()
    expect(second.dialog.queryByText(/%/)).toBeNull()
  })
})

describe('the words', () => {
  it('are the budget sheet’s in Japanese, with 目標 and not “ゴール” (#1897)', async () => {
    const target = open({}, 'ja')
    const edit = await asking('Activationの目標を編集')
    expect(edit.dialog.getByRole('button', { name: '変更を送る' })).toBeInTheDocument()
    expect(edit.dialog.getByRole('button', { name: 'やめる' })).toBeInTheDocument()
    expect(edit.dialog.getByRole('button', { name: '目標を外す' })).toBeInTheDocument()
    await edit.user.click(edit.dialog.getByRole('button', { name: '目標を外す' }))
    const waiting = await waitingLine()
    expect(waiting).toHaveTextContent('組織の鍵の署名を待っています')
    expect(waiting).toHaveTextContent('インボックスに出ています。')
    expect(document.body.textContent).not.toContain('ゴール')
    expect(target.writes).toHaveLength(1)
  })

  it('has the button that adds a target in Japanese as 目標を追加, and the form hints as AgencyWeb2 worded them (#1897)', async () => {
    open({}, 'ja')
    const { user, dialog } = await adding('Satisfaction', '目標を追加')
    await fillNew(user, dialog, '41.50', '2027-03-31', 'ja')
    expect(dialog.getByText('41.50 ではなく 41.5 と書いてください。')).toBeInTheDocument()
    await fillNew(user, dialog, '41.5', '', 'ja')
    expect(dialog.getByText('日付を選んでください')).toBeInTheDocument()
    expect(dialog.getByRole('button', { name: '保存' })).toBeDisabled()
  })
})
