import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '../../../api/client'
import { renderApp } from '../../../test/render'
import { createTestNode } from '../../../test/testDevice'

const NOW = new Date('2026-11-24T12:00:00Z')

/** The Goal tab of the unit `app`, as the owner (`outcomes`) or as a viewer the node refuses the numbers to; `answer` stands in for the node's answer to an entry. */
function open(options: { outcomes?: boolean; locale?: 'en' | 'ja'; answer?: () => Response } = {}) {
  const node = createTestNode({ chart: 'goals', now: NOW, ...(options.outcomes === false ? {} : { outcomes: true }) })
  const sent: Array<{ method: string; body: string }> = []
  const client = createApiClient(async (request) => {
    if (new URL(request.url).pathname.endsWith('/outcomes/observations') && request.method === 'POST') {
      sent.push({ method: request.method, body: await request.clone().text() })
      if (options.answer !== undefined) return options.answer()
    }
    return node.handle(request)
  })
  renderApp({ path: '/org/acme/app?tab=goal', locale: options.locale ?? 'en', node, client, enrolled: true })
  return sent
}
const card = async (name = 'Activation') => within(await screen.findByRole('article', { name }, { timeout: 5000 }))

describe('the owner’s controls of a KPI on the Goal tab', () => {
  it('are a fold of the numbers entered and a button that enters one, named by title and label only', async () => {
    open()
    const kpi = await card()
    const fold = await kpi.findByRole('button', { name: 'Show history' })
    expect(fold).toHaveAttribute('title', 'Show history')
    expect(fold).toHaveAttribute('aria-expanded', 'false')
    expect(fold).toHaveTextContent('▸')
    const add = kpi.getByRole('button', { name: 'Enter a number' })
    expect(add).toHaveAttribute('title', 'Enter a number')
    expect(add.textContent).toBe('')
    expect(kpi.getByRole('heading', { level: 4, name: 'Activation' })).toBeInTheDocument()
    expect(kpi.queryByRole('form')).not.toBeInTheDocument()
    expect(kpi.queryByRole('list')).not.toBeInTheDocument()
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
  it('opens one line with the number, the node’s today as the day, close and save, and sends the number for that day', async () => {
    const user = userEvent.setup()
    const sent = open()
    const kpi = await card()
    await user.click(await kpi.findByRole('button', { name: 'Enter a number' }))
    const line = kpi.getByRole('form', { name: 'Enter a number: Activation' })
    expect(within(line).getByLabelText('Day')).toHaveValue('2026-11-24')
    expect(within(line).getByRole('button', { name: 'Close' })).toBeInTheDocument()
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

  it.each([
    [409, 'This measure already has 5,000 numbers, the most the node keeps.'],
    [403, 'Only the owner can enter numbers.'],
    [400, 'The node refused it: not a day'],
  ])('says the node’s refusal %s in the old page’s words', async (status, says) => {
    const user = userEvent.setup()
    open({ answer: () => Response.json({ error: 'not a day' }, { status }) })
    const kpi = await card()
    await user.click(await kpi.findByRole('button', { name: 'Enter a number' }))
    await user.type(kpi.getByLabelText('Number'), '45')
    await user.click(kpi.getByRole('button', { name: 'Save' }))
    expect(await kpi.findByRole('alert')).toHaveTextContent(says)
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
  it('fold open under the course, newest first, each with its day, and fold away again', async () => {
    const user = userEvent.setup()
    open()
    const kpi = await card()
    await user.click(await kpi.findByRole('button', { name: 'Show history' }))
    const fold = kpi.getByRole('button', { name: 'Hide history' })
    expect(fold).toHaveAttribute('aria-expanded', 'true')
    expect(fold).toHaveTextContent('▾')
    const list = await kpi.findByRole('list', { name: 'History: Activation' })
    const rows = within(list).getAllByRole('listitem').map((row) => row.textContent)
    expect(rows.length).toBeGreaterThan(1)
    expect(rows[0]).toMatch(/^Nov \d+ [\d.]+%/)
    await user.click(fold)
    expect(kpi.queryByRole('list', { name: 'History: Activation' })).not.toBeInTheDocument()
  })

  it('show a number just entered, read again from the node', async () => {
    const user = userEvent.setup()
    open()
    const kpi = await card()
    await user.click(await kpi.findByRole('button', { name: 'Show history' }))
    await kpi.findByRole('list', { name: 'History: Activation' })
    await user.click(kpi.getByRole('button', { name: 'Enter a number' }))
    await user.clear(kpi.getByLabelText('Day'))
    await user.type(kpi.getByLabelText('Day'), '2026-11-23')
    await user.type(kpi.getByLabelText('Number'), '47.25')
    await user.click(kpi.getByRole('button', { name: 'Save' }))
    await waitFor(() => expect(within(kpi.getByRole('list', { name: 'History: Activation' })).getAllByRole('listitem').map((row) => row.textContent)).toContain('Nov 23 47.25%'))
  })
})

it('says its words in Japanese', async () => {
  const user = userEvent.setup()
  open({ locale: 'ja' })
  const kpi = await card()
  await user.click(await kpi.findByRole('button', { name: '数値を入れる' }))
  expect(kpi.getByRole('button', { name: '履歴を見る' })).toBeInTheDocument()
  expect(kpi.getByLabelText('日付')).toHaveValue('2026-11-24')
})
