import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { kind, line, open, openChanged, openLine, READS } from '@/test/latencyPage'

/** Opens a group's line and gives its hours. */
async function hoursOf(name: string, options: Parameters<typeof open>[0] = { metrics: 'usual' }, of = READS) {
  open(options)
  const scope = await kind(of)
  await openLine(scope, name)
  return scope.findByRole('slider', { name: `95% of each hour of ${name}` })
}
const said = (slider: HTMLElement): string => slider.getAttribute('aria-valuetext') ?? ''

describe('a group that is opened', () => {
  it('lists its calls and says which of them is over the limit', async () => {
    open({ metrics: 'slow' })
    const reads = await kind(READS)
    expect(reads.queryByRole('list', { name: '95% of each call of Inbox' })).not.toBeInTheDocument()
    await userEvent.click(line(reads, 'Inbox'))
    expect(reads.getByRole('list', { name: '95% of each call of Inbox' })).toBeInTheDocument()
    const [call] = within(reads.getByRole('list', { name: '95% of each call of Teams' })).getAllByRole('listitem')
    expect(call).toHaveTextContent('GET /api/orgs/{org}/teams/{team}/view')
    expect(within(call!).getByRole('img', { name: 'Over the limit' })).toBeInTheDocument()
  })

  it('says how many errors a call had, and nothing of a call that had none', async () => {
    openChanged({ metrics: 'usual' }, (answer) => ({ ...answer, series: answer.series.map((one) => (one.name === 'GET /api/orgs/{org}/teams/{team}/view' && one.isInNodeRead === true && one.status === '2xx' ? { ...one, errors: 12 } : { ...one, errors: 0 })) }))
    const reads = await kind(READS)
    await openLine(reads, 'Teams')
    await openLine(reads, 'Inbox')
    const calls = (group: string) => within(reads.getByRole('list', { name: `95% of each call of ${group}` })).getAllByRole('listitem')
    expect(calls('Teams').filter((call) => /Errors/.test(call.textContent ?? '')).map((call) => call.querySelector('small')?.textContent)).toEqual(['Errors 12'])
    for (const call of calls('Inbox')) expect(call).not.toHaveTextContent('Errors')
  })

  it('names another node by its host', async () => {
    open({ metrics: 'usual' })
    const calls = await kind('Calls the home node makes')
    await userEvent.click(line(calls, 'Other nodes'))
    expect(calls.getByText('peer get_view (node-b.example)')).toBeInTheDocument()
  })

  it('is the first of the page at the start, and no other', async () => {
    open({ metrics: 'usual' })
    await kind(READS)
    const opened = () => screen.getAllByRole('button', { expanded: true }).flatMap((one) => one.querySelector('.latency-name > span')?.textContent ?? [])
    expect(opened()).toEqual(['Inbox'])
    await userEvent.click(line(await kind(READS), 'Inbox'))
    expect(opened()).toEqual([])
  })

  it('stays open in another period, with the others that were opened', async () => {
    open({ metrics: 'usual' })
    await openLine(await kind(READS), 'Teams')
    await userEvent.click(screen.getByRole('button', { name: '30 days' }))
    const reads = await kind(READS)
    await waitFor(() => expect(line(reads, 'Teams')).toHaveAttribute('aria-expanded', 'true'))
    expect(line(reads, 'Inbox')).toHaveAttribute('aria-expanded', 'true')
  })

  it('folds again', async () => {
    open({ metrics: 'usual' })
    const reads = await kind(READS)
    await userEvent.click(line(reads, 'Teams'))
    await userEvent.click(line(reads, 'Teams'))
    expect(line(reads, 'Teams')).toHaveAttribute('aria-expanded', 'false')
  })

  it('has no hours for 30 days, and says so', async () => {
    open({ metrics: 'usual' })
    await kind(READS)
    await userEvent.click(screen.getByRole('button', { name: '30 days' }))
    const reads = await kind(READS)
    expect(reads.getByText('The hours are there for up to 7 days.')).toBeInTheDocument()
    expect(reads.queryByRole('slider')).not.toBeInTheDocument()
  })
})

describe('the hours', () => {
  it('are read with the arrow keys, from the newest, and an hour with no call says so', async () => {
    const slider = await hoursOf('Inbox')
    expect(slider).toHaveAttribute('aria-valuenow', '23')
    expect(said(slider)).toMatch(/, \d+ ms, 168 calls$/)
    slider.focus()
    await userEvent.keyboard('{Home}')
    expect(slider).toHaveAttribute('aria-valuenow', '0')
    expect(said(slider)).toMatch(/, No calls$/)
    await userEvent.keyboard('{ArrowLeft}')
    expect(slider).toHaveAttribute('aria-valuenow', '0')
    await userEvent.keyboard('{ArrowRight}')
    expect(said(slider)).toMatch(/, 5 ms, 168 calls$/)
    await userEvent.keyboard('{End}')
    expect(slider).toHaveAttribute('aria-valuenow', '23')
  })

  it('leave a gap for an hour with no call: the line stops and starts again', async () => {
    const slider = await hoursOf('Inbox')
    expect(slider.querySelector('.latency-line')?.getAttribute('d')?.match(/M/g)?.length).toBeGreaterThan(1)
  })

  it('say that an hour is over the limit, and draw that part of the line in red', async () => {
    const slider = await hoursOf('Teams', { metrics: 'slow' })
    slider.focus()
    await userEvent.keyboard('{Home}{ArrowRight}{ArrowRight}')
    expect(said(slider)).toMatch(/Over the limit$/)
    expect(slider.querySelector('.latency-line[data-over]')).not.toBeNull()
    expect(screen.queryByRole('button', { name: 'About the 95% of each hour' })).not.toBeInTheDocument()
  })

  it('never say over where a point is the slowest call’s, and say what a point is', async () => {
    const slider = await hoursOf('Teams', { metrics: 'slow', metricsWithoutHourBuckets: true })
    slider.focus()
    await userEvent.keyboard('{Home}{ArrowRight}{ArrowRight}')
    expect(said(slider)).toMatch(/It cannot be told whether it is over the limit$/)
    expect(slider.querySelector('.latency-line[data-over]')).toBeNull()
    expect(screen.getByRole('button', { name: 'About the 95% of each hour' })).toBeInTheDocument()
    expect(screen.getByText(/A point is the 95% of the slowest call of that hour/)).toBeInTheDocument()
  })

  it('have no limit to be drawn where the kind has none', async () => {
    const slider = await hoursOf('Usage', { metrics: 'usual' }, 'Its other answers')
    expect(slider.querySelector('.latency-limit')).toBeNull()
    expect(slider.querySelector('.latency-line[data-over]')).toBeNull()
  })
})
