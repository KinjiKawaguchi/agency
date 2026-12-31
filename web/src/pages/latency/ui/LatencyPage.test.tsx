import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { createMockNode } from '@/mock/node'
import { heldNode } from '@/test/heldNode'
import { kind, line, linesIn, open, openChanged, READS } from '@/test/latencyPage'
import { renderApp } from '@/test/render'

/** What the page says of all its limits at once: the frame has status lines of its own. */
const summary = (): HTMLElement => within(screen.getByRole('main')).getAllByRole('status').find((one) => one.closest('.latency') !== null)!
const title = () => screen.findByRole('heading', { level: 1, name: 'Latency' })

describe('who has the page', () => {
  beforeEach(() => window.localStorage.clear())

  it('leads who the node does not give the numbers to into the settings, takes the entry off the menu, and says nothing', async () => {
    window.localStorage.setItem('agency.trials', 'on')
    window.localStorage.setItem('agency.latency', 'on')
    open()
    expect(await screen.findByRole('heading', { level: 1, name: 'Settings' })).toBeInTheDocument()
    expect(screen.queryByRole('heading', { name: 'Latency' })).not.toBeInTheDocument()
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
    expect(window.localStorage.getItem('agency.latency')).toBeNull()
  })

  it('draws no word of the page before the node has answered', async () => {
    const node = createMockNode({ metrics: 'usual' })
    const { client, release } = heldNode(node, ['/api/metrics'])
    renderApp({ path: '/latency', node, client, enrolled: true })
    await waitFor(() => expect(document.querySelector('main .skeleton')).not.toBeNull())
    expect(screen.queryByRole('heading', { name: 'Latency' })).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: '7 days' })).not.toBeInTheDocument()
    release()
    expect(await title()).toBeInTheDocument()
  })
})

describe('what stands in place of the numbers', () => {
  it('says that the node does not measure, which is no alert', async () => {
    open({ metrics: 'absent' })
    expect(await screen.findByText('This home node does not measure its latency.')).toBeInTheDocument()
    expect(screen.queryByRole('group', { name: 'Period' })).not.toBeInTheDocument()
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
  })

  it('alerts when the node could not answer', async () => {
    open({ metricsFailWith: 503 })
    expect(await screen.findByRole('alert')).toHaveTextContent('The node could not answer just now. Try again in a moment.')
  })

  it('says the measurements could not be read and offers a retry instead of period choices', async () => {
    open({ metricsFailWith: 422 })
    const failure = await screen.findByRole('alert')
    expect(failure).toHaveTextContent('Could not read the latency measurements.')
    expect(within(failure).getByRole('button', { name: 'Load again' })).toBeEnabled()
    expect(screen.queryByRole('group', { name: 'Period' })).not.toBeInTheDocument()
  })

  it('can return to a working period after another period cannot be read', async () => {
    const node = createMockNode({ metrics: 'usual' })
    const client = createApiClient(async (request) => {
      const url = new URL(request.url, 'http://mock.local')
      if (url.pathname === '/api/metrics' && url.searchParams.get('days') === '7') return Response.json({}, { status: 503 })
      return node.handle(request)
    })
    renderApp({ path: '/latency', node, client, enrolled: true, retryDelays: [0, 0] })
    await kind(READS)
    await userEvent.click(screen.getByRole('button', { name: '7 days' }))
    await screen.findByRole('alert')
    await userEvent.click(screen.getByRole('button', { name: '1 day' }))
    expect((await kind(READS)).getAllByText('Limit 100 ms')[0]).toBeVisible()
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
  })

  it('reads again at a press: lines stand under the name of the page until the node answers', async () => {
    const node = createMockNode({ metrics: 'usual' })
    let isDown = true
    let release: () => void = () => undefined
    const held = new Promise<void>((resolve) => (release = resolve))
    const client = createApiClient(async (request) => {
      if (new URL(request.url, 'http://mock.local').pathname !== '/api/metrics') return node.handle(request)
      if (isDown) return new Response('{}', { status: 503 })
      await held
      return node.handle(request)
    })
    renderApp({ path: '/latency', node, client, enrolled: true })
    const again = await screen.findByRole('button', { name: 'Load again' })
    isDown = false
    await userEvent.click(again)
    await waitFor(() => expect(screen.queryByRole('alert')).not.toBeInTheDocument())
    expect(await title()).toBeInTheDocument()
    expect(document.querySelector('.latency .skeleton')).not.toBeNull()
    release()
    await kind(READS)
  })

  it('says that nothing was measured, which is not 0 ms and is not within any limit', async () => {
    open({ metrics: 'empty' })
    expect(await screen.findByText('Nothing was measured in this period yet.')).toBeInTheDocument()
    expect(screen.getByRole('group', { name: 'Period' })).toBeInTheDocument()
    expect(screen.queryByText(/0 ms|limit/i)).not.toBeInTheDocument()
  })

  it('does not say an answer it cannot read in the words of its own fields', async () => {
    openChanged({ metrics: 'usual' }, (answer) => ({ ...answer, series: answer.series.map((one) => ({ ...one, buckets: [1] })) }))
    expect(await screen.findByRole('alert')).not.toHaveTextContent(/buckets/)
  })
})

describe('the numbers against their limits', () => {
  it('says once that all is within, and marks no line', async () => {
    open({ metrics: 'usual' })
    const reads = await kind(READS)
    expect(summary()).toHaveTextContent('All within the limits')
    expect(screen.queryByRole('img', { name: 'Over the limit' })).not.toBeInTheDocument()
    expect(reads.getAllByText('Limit 100 ms')[0]).toBeInTheDocument()
    // The busiest first.
    expect(linesIn(reads)).toEqual(['Inbox', 'Teams'])
  })

  it('marks a group that is over, puts it first, and counts it above', async () => {
    open({ metrics: 'slow' })
    const reads = await kind(READS)
    expect(summary()).toHaveTextContent('1 over the limit')
    expect(linesIn(reads)).toEqual(['Teams', 'Inbox'])
    expect(within(line(reads, 'Teams')).getByRole('img', { name: 'Over the limit' })).toBeInTheDocument()
    expect(within(line(reads, 'Inbox')).queryByRole('img')).not.toBeInTheDocument()
  })

  it('does not say that all is within while a call is over inside a group that is not, and marks the closed line of that group', async () => {
    openChanged({ metrics: 'usual' }, (answer) => {
      const busy = answer.series.find((one) => one.group === 'desk' && one.isInNodeRead === true)!
      const buckets = (busy.buckets as number[]).map((_, at) => (at === 9 ? 1 : 0))
      return { ...answer, series: [...answer.series, { ...busy, name: 'GET /api/rare', count: 1, buckets, byHour: [] }] }
    })
    const reads = await kind(READS)
    expect(summary()).toHaveTextContent('1 over the limit')
    expect(within(line(reads, 'Inbox')).getByRole('img', { name: '1 of its calls over the limit' })).toBeInTheDocument()
  })

  it('does not say over where the limit lies inside the step of the 95%', async () => {
    openChanged({ metrics: 'slow' }, (answer) => ({ ...answer, budget: { inNodeReadP95Ms: 600 } }))
    const reads = await kind(READS)
    expect(within(line(reads, 'Teams')).getByRole('img', { name: 'It cannot be told whether it is over the limit' })).toBeInTheDocument()
    expect(summary()).toHaveTextContent('For 1, it cannot be told')
  })

  it('gives the answers that wait for a team no limit', async () => {
    open({ metrics: 'usual' })
    const answers = await kind('Its other answers')
    expect(linesIn(answers)).toEqual(['Teams', 'Usage', 'Evaluation', 'Devices'])
    expect(answers.queryByText(/^Limit/)).not.toBeInTheDocument()
    expect(within(line(answers, 'Usage')).queryByRole('img')).not.toBeInTheDocument()
  })

  it('reads a line aloud with a word before each number, from the group’s steps put together', async () => {
    open({ metrics: 'usual' })
    expect(line(await kind(READS), 'Inbox')).toHaveAccessibleName('Inbox 95% 5 ms Median 2 ms 99% 5 ms Calls 4,040 Errors 0')
    expect(line(await kind('Its other answers'), 'Usage')).toHaveAccessibleName('Usage 95% 5,000 ms Median 1,000 ms 99% over 30 s Calls 102 Errors 0')
    expect(line(await kind(READS), 'Teams')).toHaveAccessibleName(/Errors 4$/)
  })
})

describe('the kinds', () => {
  it('keeps what each client waited for apart from the node’s own times', async () => {
    open({ metrics: 'clients' })
    const web = await kind('What the browser waited for')
    expect(linesIn(web)).toEqual(['Usage', 'Inbox', 'Teams'])
    expect(line(web, 'Inbox')).toHaveAccessibleName(/95% 50 ms/)
    // A call that got no answer is an error, and slower than the last step.
    expect(line(web, 'Usage')).toHaveAccessibleName(/^Usage Over the limit 95% over 30 s .*Errors 3$/)
    expect(linesIn(await kind('What the iPhone app waited for'))).toEqual(['Teams'])
    expect(screen.getAllByRole('region').map((one) => one.querySelector('h2')?.textContent)).toEqual([READS, 'Its other answers', 'What the browser waited for', 'What the iPhone app waited for', 'Calls the home node makes', 'Goals of the operator'])
  })

  it('leaves out a client nothing was measured of, and names one it does not know by no word of the node', async () => {
    openChanged({ metrics: 'clients' }, (answer) => ({ ...answer, series: answer.series.map((one) => (one.client === 'ios' ? { ...one, client: 'tablet' } : one)) }))
    expect(linesIn(await kind('What another app waited for'))).toEqual(['Teams'])
    expect(screen.queryByRole('region', { name: 'What the iPhone app waited for' })).not.toBeInTheDocument()
    expect(screen.queryByText(/tablet/)).not.toBeInTheDocument()
  })

  it('names a group by the node’s own word when it has no name, and never by what every object has', async () => {
    openChanged({ metrics: 'usual' }, (answer) => ({ ...answer, series: answer.series.map((one) => (one.group === 'usage' ? { ...one, group: 'constructor' } : one)) }))
    expect(linesIn(await kind('Its other answers'))).toContain('constructor')
  })

  it('says each goal, what was measured, and what the node says of it', async () => {
    open({ metrics: 'slow' })
    const goals = (await kind('Goals of the operator')).getAllByRole('listitem').map((one) => one.textContent)
    expect(goals).toEqual(['Teams at most 100 ms measured 1,000 ms Not met', 'Inbox at most 50 ms measured 5 ms Met', 'Usage at most 3,000 ms measured 5,000 ms Cannot be told', 'Evaluation at most 2,000 ms  Not known yet'])
  })
})

describe('the period', () => {
  it('asks for the hours of 1 and 7 days, and not of 30, and shows no number of the period before under the new one', async () => {
    const node = createMockNode({ metrics: 'usual' })
    const asked: string[] = []
    let release: () => void = () => undefined
    const held = new Promise<void>((resolve) => {
      release = resolve
    })
    const client = createApiClient(async (request) => {
      const url = new URL(request.url, 'http://mock.local')
      if (url.pathname === '/api/metrics') asked.push(url.search)
      if (url.pathname === '/api/metrics' && url.searchParams.get('days') === '7') await held
      return node.handle(request)
    })
    const user = userEvent.setup()
    renderApp({ path: '/latency', node, client, enrolled: true })
    await kind(READS)
    await user.click(screen.getByRole('button', { name: '7 days' }))
    expect(screen.getByRole('button', { name: '7 days' })).toHaveAttribute('aria-pressed', 'true')
    await waitFor(() => expect(screen.queryByRole('region', { name: READS })).not.toBeInTheDocument())
    expect(document.querySelector('.latency .skeleton')).not.toBeNull()
    release()
    await kind(READS)
    await user.click(screen.getByRole('button', { name: '30 days' }))
    await waitFor(() => expect(asked).toEqual(['?days=1&hourBuckets=1', '?days=7&hourBuckets=1', '?days=30']))
  })
})

it('reads in Japanese, with the words of the glossary', async () => {
  open({ metrics: 'slow' }, { locale: 'ja' })
  const reads = await kind('ホームノードの応答')
  expect(await screen.findByRole('heading', { level: 1, name: 'レイテンシ' })).toBeInTheDocument()
  expect(summary()).toHaveTextContent('1件が上限を超えています')
  expect(linesIn(reads)).toContain('インボックス')
})
