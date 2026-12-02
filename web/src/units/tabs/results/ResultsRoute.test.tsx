import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '../../../api/client'
import { renderApp } from '../../../test/render'
import { createTestNode } from '../../../test/testDevice'

it('opens the real results tab from its URL and keeps the org numbers when another unit is selected', async () => {
  const node = createTestNode({ chart: 'sample', outcomes: true, now: new Date('2026-11-24T12:00:00Z') })
  const fetcher = vi.fn((request: Request) => node.handle(request))
  const { history } = renderApp({ path: '/org/acme/dev?tab=results', node, client: createApiClient(fetcher), enrolled: true })
  const frame = await screen.findByRole('region', { name: 'Results' })
  expect(await within(frame).findByText('These numbers are for the whole org. Numbers for individual units are not available yet.')).toBeInTheDocument()
  const labels = within(frame).getAllByRole('article').map((article) => article.getAttribute('aria-label'))
  expect(labels.length).toBeGreaterThan(0)
  expect(within(frame).queryByRole('button')).not.toBeInTheDocument()
  const reads = () => fetcher.mock.calls.map(([request]) => new URL(request.url, 'http://mock.local')).filter((url) => url.pathname.endsWith('/outcomes') && url.searchParams.get('days') === '90')
  expect(reads().map((url) => url.pathname)).toEqual(['/api/orgs/acme/outcomes'])

  await userEvent.setup().click(screen.getByRole('button', { name: /^App$/ }))
  await waitFor(() => expect(history.location.pathname).toBe('/org/acme/app'))
  expect(history.location.search).toContain('tab=results')
  expect(within(frame).getAllByRole('article').map((article) => article.getAttribute('aria-label'))).toEqual(labels)
  expect(reads()).toHaveLength(1)
})
