import { waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { kind, line, open, READS } from '@/test/latencyPage'

const failed = vi.hoisted(() => vi.fn())
vi.mock('./HourTrend', () => {
  failed()
  throw new Error('the hours did not arrive')
})

it('leaves the hours out when their file cannot be loaded, and still lists the calls', async () => {
  open({ metrics: 'usual' })
  const reads = await kind(READS)
  await userEvent.click(line(reads, 'Teams'))
  const place = () => document.querySelector('.latency-coming')
  expect(place()).not.toBeNull()
  await waitFor(() => expect(place()).toBeNull())
  expect(failed).toHaveBeenCalled()
  expect(reads.queryByRole('slider')).not.toBeInTheDocument()
  expect(within(reads.getByRole('list', { name: '95% of each call of Teams' })).getAllByRole('listitem')).not.toHaveLength(0)
})
