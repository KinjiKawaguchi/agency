import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import type { Outcomes } from '@/api/outcomesApi'
import { currentQueryClient, renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { warmUnitPages } from '@/test/warmPages'

beforeAll(() => warmUnitPages())

const NOW = new Date('2026-11-24T12:00:00Z')

/** The Goal tab of the unit `app`, as the owner (`outcomes`) or as a viewer the node refuses the numbers to; `answer` stands in for the node's answer to an entry. */
function open(options: { outcomes?: boolean; unit?: string; locale?: 'en' | 'ja'; answer?: () => Response | Promise<Response>; history?: () => Response | Promise<Response> } = {}) {
  const node = createTestNode({ chart: 'goals', now: NOW, ...(options.outcomes === false ? {} : { outcomes: true }) })
  const sent: Array<{ method: string; body: string }> = []
  const client = createApiClient(async (request) => {
    const isObservations = new URL(request.url).pathname.endsWith('/outcomes/observations')
    if (isObservations && request.method === 'POST') {
      sent.push({ method: request.method, body: await request.clone().text() })
      if (options.answer !== undefined) return options.answer()
    }
    if (isObservations && request.method === 'GET' && options.history !== undefined) return options.history()
    return node.handle(request)
  })
  renderApp({ path: `/org/acme/${options.unit ?? 'app'}?tab=goal`, locale: options.locale ?? 'en', node, client, enrolled: true })
  return sent
}
const card = async (name = 'Activation') => within(await screen.findByRole('article', { name }, { timeout: 5000 }))

describe('the owner’s controls of a KPI on the Goal tab', () => {
  it('are a button that opens the numbers entered and one that enters a number, named by title and label only', async () => {
    open()
    const kpi = await card()
    const fold = await kpi.findByRole('button', { name: 'Show history for Activation' })
    expect(fold).toHaveAttribute('title', 'Show history for Activation')
    expect(fold).toHaveAttribute('aria-expanded', 'false')
    const add = kpi.getByRole('button', { name: 'Enter a number' })
    expect(add).toHaveAttribute('title', 'Enter a number')
    expect(add.textContent).toBe('')
    expect(kpi.getByRole('heading', { level: 4, name: 'Activation' })).toBeInTheDocument()
    expect(kpi.queryByRole('form')).not.toBeInTheDocument()
    expect(kpi.queryByRole('table')).not.toBeInTheDocument()
  })

  it('are not there, nor disabled, nor empty, for a viewer the node refuses the numbers to', async () => {
    open({ outcomes: false })
    const kpi = await card()
    await new Promise((resolve) => setTimeout(resolve, 300))
    expect(kpi.queryByRole('button')).not.toBeInTheDocument()
    expect(kpi.queryByRole('form')).not.toBeInTheDocument()
  })
})

describe('entering a number', () => {
  it('opens a named popover with the number, day, close and save, and sends the number for that day', async () => {
    const user = userEvent.setup()
    const sent = open()
    const kpi = await card()
    await user.click(await kpi.findByRole('button', { name: 'Enter a number' }))
    const popover = within(kpi.getByRole('dialog', { name: 'Record a number for Activation' }))
    const line = popover.getByRole('form', { name: 'Enter a number: Activation' })
    expect(within(line).getByLabelText('Day')).toHaveValue('2026-11-24')
    expect(popover.getByRole('button', { name: 'Close' })).toBeInTheDocument()
    await user.type(within(line).getByLabelText('Number'), '45.5')
    await user.click(within(line).getByRole('button', { name: 'Save' }))
    await waitFor(() => expect(sent).toHaveLength(1))
    expect(JSON.parse(sent[0]?.body ?? '{}')).toEqual({ kpi: 'activation', date: '2026-11-24', value: 45.5 })
    expect(await screen.findByText('Saved 45.5% for 2026-11-24.')).toBeInTheDocument()
    expect(within(line).getByLabelText('Number')).toHaveValue('')
  })

  it('says a number that is not one, and sends nothing', async () => {
    const user = userEvent.setup()
    const sent = open()
    const kpi = await card()
    await user.click(await kpi.findByRole('button', { name: 'Enter a number' }))
    await user.type(kpi.getByLabelText('Number'), 'forty')
    await user.click(kpi.getByRole('button', { name: 'Save' }))
    expect(await kpi.findByRole('alert')).toHaveTextContent('The number must be written with digits')
    expect(sent).toEqual([])
  })

  it('takes a KPI in seconds as a duration, as its card writes it, and sends the seconds', async () => {
    const user = userEvent.setup()
    const sent = open({ unit: 'dev' })
    const kpi = await card('Lead time of a feature')
    await user.click(await kpi.findByRole('button', { name: 'Enter a number' }))
    const field = kpi.getByLabelText('Number')
    expect(field).toHaveAttribute('placeholder', 'such as 2d, 1.5h, 45m')
    expect(field).toHaveAttribute('inputmode', 'text')
    await user.type(field, '1h30m')
    await user.click(kpi.getByRole('button', { name: 'Save' }))
    await waitFor(() => expect(sent).toHaveLength(1))
    expect(JSON.parse(sent[0]?.body ?? '{}')).toEqual({ kpi: 'lead-time', date: '2026-11-24', value: 5400 })
    expect(await screen.findByText('Saved 1.5h for 2026-11-24.')).toBeInTheDocument()
  })

  it.each(['172800', '2 days', '1h2h', 'forty'])('says how a duration is written when %j is typed for a KPI in seconds, and sends nothing', async (typed) => {
    const user = userEvent.setup()
    const sent = open({ unit: 'dev' })
    const kpi = await card('Lead time of a feature')
    await user.click(await kpi.findByRole('button', { name: 'Enter a number' }))
    await user.type(kpi.getByLabelText('Number'), typed)
    await user.click(kpi.getByRole('button', { name: 'Save' }))
    expect(await kpi.findByRole('alert')).toHaveTextContent('Write days, hours and minutes, such as 2d, 1.5h, 1h 30m or 45m.')
    expect(sent).toEqual([])
  })

  it('has no hint for a KPI that is a number, and still says its own sentence for a value that is none', async () => {
    const user = userEvent.setup()
    open()
    const kpi = await card()
    await user.click(await kpi.findByRole('button', { name: 'Enter a number' }))
    expect(kpi.getByLabelText('Number')).not.toHaveAttribute('placeholder')
    expect(kpi.getByLabelText('Number')).toHaveAttribute('inputmode', 'decimal')
    await user.type(kpi.getByLabelText('Number'), '2d')
    await user.click(kpi.getByRole('button', { name: 'Save' }))
    expect(await kpi.findByRole('alert')).toHaveTextContent('The number must be written with digits')
  })

  it.each([
    [409, 'This measure already has 5,000 numbers, the most the node keeps.'],
    [403, 'Only the owner can enter numbers.'],
    [400, 'The node did not accept it: “not a day”'],
  ])('says the node’s refusal %s in the old page’s words', async (status, says) => {
    const user = userEvent.setup()
    open({ answer: () => Response.json({ error: 'not a day' }, { status }) })
    const kpi = await card()
    await user.click(await kpi.findByRole('button', { name: 'Enter a number' }))
    await user.type(kpi.getByLabelText('Number'), '45')
    await user.click(kpi.getByRole('button', { name: 'Save' }))
    expect(await kpi.findByRole('alert')).toHaveTextContent(says)
  })

  it('says a refusal of the node at 500 or above, and a call that never reached it, in the words of any failed call', async () => {
    const user = userEvent.setup()
    open({ answer: () => Response.json({ error: 'not a day' }, { status: 500 }) })
    const kpi = await card()
    await user.click(await kpi.findByRole('button', { name: 'Enter a number' }))
    await user.type(kpi.getByLabelText('Number'), '45')
    await user.click(kpi.getByRole('button', { name: 'Save' }))
    expect(await kpi.findByRole('alert')).toHaveTextContent('The node could not answer just now. Try again in a moment.')
    expect(kpi.getByRole('alert')).not.toHaveTextContent('not a day')
  })

  it('says a call that never reached the node in the words of any failed call', async () => {
    const user = userEvent.setup()
    open({ answer: () => Promise.reject(new TypeError('Failed to fetch')) })
    const kpi = await card()
    await user.click(await kpi.findByRole('button', { name: 'Enter a number' }))
    await user.type(kpi.getByLabelText('Number'), '45')
    await user.click(kpi.getByRole('button', { name: 'Save' }))
    expect(await kpi.findByRole('alert')).toHaveTextContent('The node cannot be reached. Try again in a moment.')
  })

  it('marks the field that is wrong, and only that one', async () => {
    const user = userEvent.setup()
    open()
    const kpi = await card()
    await user.click(await kpi.findByRole('button', { name: 'Enter a number' }))
    expect(kpi.getByLabelText('Number')).toHaveAttribute('aria-invalid', 'false')
    expect(kpi.getByLabelText('Day')).toHaveAttribute('aria-invalid', 'false')
    await user.type(kpi.getByLabelText('Number'), 'forty')
    await user.click(kpi.getByRole('button', { name: 'Save' }))
    await kpi.findByRole('alert')
    expect(kpi.getByLabelText('Number')).toHaveAttribute('aria-invalid', 'true')
    expect(kpi.getByLabelText('Day')).toHaveAttribute('aria-invalid', 'false')
    await user.clear(kpi.getByLabelText('Number'))
    await user.type(kpi.getByLabelText('Number'), '45')
    await user.clear(kpi.getByLabelText('Day'))
    await user.type(kpi.getByLabelText('Day'), '2026-12-20')
    await user.click(kpi.getByRole('button', { name: 'Save' }))
    expect(await kpi.findByText(/The day must be a real day/)).toBeInTheDocument()
    expect(kpi.getByLabelText('Day')).toHaveAttribute('aria-invalid', 'true')
    expect(kpi.getByLabelText('Number')).toHaveAttribute('aria-invalid', 'false')
  })

  it('keeps the page where it is when saved: the form is not sent by the browser', async () => {
    const user = userEvent.setup()
    open()
    const kpi = await card()
    await user.click(await kpi.findByRole('button', { name: 'Enter a number' }))
    let isLeftToBrowser: boolean | undefined
    const seen = (event: Event): void => {
      isLeftToBrowser = !event.defaultPrevented
    }
    window.addEventListener('submit', seen)
    await user.type(kpi.getByLabelText('Number'), '45')
    await user.click(kpi.getByRole('button', { name: 'Save' }))
    window.removeEventListener('submit', seen)
    expect(isLeftToBrowser).toBe(false)
  })

  it('reads again what a saved number changes, the numbers, the readings and that KPI’s history, and nothing else', async () => {
    const user = userEvent.setup()
    open()
    const kpi = await card()
    const client = currentQueryClient()
    await waitFor(() => expect(client.getQueryState(['org-chart', 'acme'])?.status).toBe('success'))
    client.setQueryData(['readings', 'acme'], { readings: [] })
    client.setQueryData(['number-history', 'acme', 'activation'], [])
    client.setQueryData(['number-history', 'acme', 'revenue'], [])
    const outcomes = client.getQueryCache().findAll({ queryKey: ['outcomes', 'acme'] })
    expect(outcomes.length).toBeGreaterThan(0)
    const readAt = outcomes.map((query) => query.state.dataUpdatedAt)
    const chartAt = client.getQueryState(['org-chart', 'acme'])?.dataUpdatedAt
    // The tab reads the readings itself, so they are read again at once and are not left marked: that they were read again is the test.
    const readingsAt = client.getQueryState(['readings', 'acme'])?.dataUpdatedAt
    await user.click(await kpi.findByRole('button', { name: 'Enter a number' }))
    await user.type(kpi.getByLabelText('Number'), '45')
    await user.click(kpi.getByRole('button', { name: 'Save' }))
    await screen.findByText(/^Saved 45%/)
    await waitFor(() => expect(client.getQueryState(['readings', 'acme'])?.dataUpdatedAt).not.toBe(readingsAt))
    expect(client.getQueryState(['number-history', 'acme', 'activation'])?.isInvalidated).toBe(true)
    expect(client.getQueryState(['number-history', 'acme', 'revenue'])?.isInvalidated).toBe(false)
    await waitFor(() => expect(outcomes.map((query) => query.state.dataUpdatedAt)).not.toEqual(readAt))
    expect(client.getQueryState(['org-chart', 'acme'])?.isInvalidated).toBe(false)
    expect(client.getQueryState(['org-chart', 'acme'])?.dataUpdatedAt).toBe(chartAt)
  })

  it('goes away, with the fold, when the node’s numbers come back without the KPI', async () => {
    const user = userEvent.setup()
    open()
    const kpi = await card()
    await user.click(await kpi.findByRole('button', { name: 'Enter a number' }))
    await user.click(kpi.getByRole('button', { name: 'Show history for Activation' }))
    await kpi.findByRole('table', { name: 'History: Activation' })
    await act(async () => {
      currentQueryClient().setQueriesData<Outcomes>({ queryKey: ['outcomes', 'acme'] }, (old) => (old === undefined ? old : { ...old, series: old.series.filter((one) => one.kpi.id !== 'activation') }))
    })
    await waitFor(() => expect(kpi.queryByRole('form')).not.toBeInTheDocument())
    expect(kpi.queryByRole('list')).not.toBeInTheDocument()
    expect(kpi.queryByRole('button')).not.toBeInTheDocument()
    expect(kpi.getByRole('heading', { level: 4, name: 'Activation' })).toBeInTheDocument()
  })

  it('closes the line with its close button', async () => {
    const user = userEvent.setup()
    open()
    const kpi = await card()
    await user.click(await kpi.findByRole('button', { name: 'Enter a number' }))
    await user.click(kpi.getByRole('button', { name: 'Close' }))
    expect(kpi.queryByRole('form')).not.toBeInTheDocument()
  })
})

describe('the numbers entered', () => {
  it('open under the course, newest first, each with its day, and fold away again', async () => {
    const user = userEvent.setup()
    open()
    const kpi = await card()
    await user.click(await kpi.findByRole('button', { name: 'Show history for Activation' }))
    const fold = kpi.getByRole('button', { name: 'Hide history for Activation' })
    expect(fold).toHaveAttribute('aria-expanded', 'true')
    const table = within(await kpi.findByRole('table', { name: 'History: Activation' }))
    expect(table.getAllByRole('columnheader').map((head) => head.textContent)).toEqual(['Day', 'Number'])
    const rows = table.getAllByRole('row').slice(1)
    expect(rows.length).toBeGreaterThan(1)
    expect(within(rows[0]!).getByRole('rowheader')).toHaveTextContent(/^Nov \d+$/)
    expect(within(rows[0]!).getByRole('cell')).toHaveTextContent(/^[\d.]+%$/)
    await user.click(fold)
    expect(kpi.queryByRole('table', { name: 'History: Activation' })).not.toBeInTheDocument()
  })

  it('are a bar while they are read, with nothing said', async () => {
    const user = userEvent.setup()
    open({ history: () => new Promise<Response>(() => undefined) })
    const kpi = await card()
    await user.click(await kpi.findByRole('button', { name: 'Show history for Activation' }))
    await waitFor(() => expect(screen.getByRole('article', { name: 'Activation' }).querySelector('[aria-busy="true"] .skeleton')).not.toBeNull())
    expect(kpi.queryByRole('alert')).not.toBeInTheDocument()
    expect(kpi.queryByText('No number has been entered yet.')).not.toBeInTheDocument()
  })

  it('say why when they could not be read', async () => {
    const user = userEvent.setup()
    open({ history: () => Response.json({ error: 'down' }, { status: 403 }) })
    const kpi = await card()
    await user.click(await kpi.findByRole('button', { name: 'Show history for Activation' }))
    expect(await kpi.findByRole('alert')).toHaveTextContent('The node did not give the answer.')
    expect(kpi.queryByRole('table', { name: 'History: Activation' })).not.toBeInTheDocument()
  })

  it('say that none was entered when the node has none', async () => {
    const user = userEvent.setup()
    open({ history: () => Response.json([]) })
    const kpi = await card()
    await user.click(await kpi.findByRole('button', { name: 'Show history for Activation' }))
    expect(await kpi.findByText('No number has been entered yet.')).toBeInTheDocument()
    expect(kpi.queryByRole('table', { name: 'History: Activation' })).not.toBeInTheDocument()
  })

  it('show a number just entered, read again from the node', async () => {
    const user = userEvent.setup()
    open()
    const kpi = await card()
    await user.click(await kpi.findByRole('button', { name: 'Show history for Activation' }))
    await kpi.findByRole('table', { name: 'History: Activation' })
    await user.click(kpi.getByRole('button', { name: 'Enter a number' }))
    await user.clear(kpi.getByLabelText('Day'))
    await user.type(kpi.getByLabelText('Day'), '2026-11-23')
    await user.type(kpi.getByLabelText('Number'), '47.25')
    await user.click(kpi.getByRole('button', { name: 'Save' }))
    const table = within(kpi.getByRole('table', { name: 'History: Activation' }))
    await waitFor(() => expect(within(table.getByRole('row', { name: /^Nov 23 47\.25%$/ })).getByRole('cell')).toHaveTextContent('47.25%'))
  })
})

it('says its words in Japanese', async () => {
  const user = userEvent.setup()
  open({ locale: 'ja' })
  const kpi = await card()
  await user.click(await kpi.findByRole('button', { name: '数値を入れる' }))
  expect(kpi.getByRole('button', { name: 'Activationの履歴を見る' })).toBeInTheDocument()
  expect(kpi.getByLabelText('数字')).toBeInTheDocument()
  expect(kpi.getByLabelText('日付')).toHaveValue('2026-11-24')
})
