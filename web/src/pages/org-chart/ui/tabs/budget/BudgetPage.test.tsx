import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { budgetChart, budgetFunding, teamBudget } from '@/test/unitBudget'

it('opens the registered budget tab and keeps it when following a child breakdown', async () => {
  const node = createTestNode({ chart: 'sample' })
  const client = createApiClient(async request => {
    const path = new URL(request.url).pathname
    if (path === '/api/orgs/acme/chart') return Response.json(budgetChart)
    if (path === '/api/funding') return Response.json(budgetFunding.funding)
    if (path.endsWith('/progress')) return Response.json(budgetFunding)
    if (path.endsWith('/budget')) return Response.json(teamBudget(path.includes('/design/') ? 10 : path.includes('/product/') ? 30 : 60))
    const response = await node.handle(request)
    if (path !== '/api/about') return response
    const about = await response.json()
    return Response.json({ ...about, capabilities: [...about.capabilities, 'budget', 'orgProgress'] })
  })
  const user = userEvent.setup()
  const { history } = renderApp({ path: '/org/acme/design?tab=budget', node, client, locale: 'ja', enrolled: true })
  const frame = await screen.findByRole('region', { name: '予算' })
  expect(await within(frame).findByText('$100')).toBeInTheDocument()
  expect(within(frame).getByRole('heading', { name: '週次予算と使った金額' })).toBeInTheDocument()
  expect(within(frame).getByRole('region', { name: '週次予算と使った金額' }).querySelector('.part-head > .icon')).not.toBeNull()
  await user.click(within(frame).getByRole('link', { name: '調査' }))
  await waitFor(() => expect(history.location.pathname).toBe('/org/acme/research'))
  expect(history.location.search).toContain('tab=budget')
  await waitFor(() => expect(frame.querySelector('.budget-number')).toHaveTextContent('$60'))
  expect(within(await screen.findByRole('navigation', { name: '調査のページ' })).getByRole('link', { name: '予算' })).toHaveAttribute('aria-current', 'page')
})
