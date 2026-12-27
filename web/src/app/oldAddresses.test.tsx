import { screen, waitFor } from '@testing-library/react'
import { renderApp } from '../test/render'
import { createTestNode } from '../test/testDevice'

const node = () => createTestNode({ chart: 'sample', tickets: true, outcomes: true, members: true, history: 3, moreOrgs: true })

describe('an address that names no screen', () => {
  it.each(['/units/dev', '/overview', '/people', '/live', '/tickets', '/outcomes', '/costs', '/evaluation', '/members', '/history'])('%s opens none, and leads to none', async (path) => {
    const { history } = renderApp({ path, node: node(), enrolled: true })
    expect(await screen.findByText('Not Found')).toBeInTheDocument()
    expect(history.location.pathname).toBe(path)
    expect(screen.getByRole('navigation', { name: 'Main menu' })).toBeInTheDocument()
  })
})

it('leads the row the node’s speeds had in the settings to their page', async () => {
  const { history } = renderApp({ path: '/settings?item=speed', node: createTestNode({ metrics: 'usual' }), enrolled: true })
  expect(await screen.findByRole('heading', { level: 1, name: 'Latency' })).toBeInTheDocument()
  expect(history.location.pathname).toBe('/latency')
})

describe('a search parameter that a screen does not have', () => {
  it('opens no unit on the organization screen, which is read from the path alone', async () => {
    const { history } = renderApp({ path: '/org?org=acme&unit=dev&team=app', node: node(), enrolled: true })
    expect((await screen.findAllByRole('group', { name: 'Tree of units' })).length).toBeGreaterThan(0)
    expect(history.location.pathname).toBe('/org')
    expect(screen.queryByRole('heading', { level: 2, name: 'Development' })).not.toBeInTheDocument()
  })

  it('narrows nothing in the inbox', async () => {
    renderApp({ path: '/desk?team=lab%2Fnotebook', moreOrgs: true })
    await waitFor(() => expect(screen.getByRole('button', { name: 'Search and narrow' })).toBeEnabled())
    expect(screen.queryByRole('group', { name: 'Conditions applied' })).not.toBeInTheDocument()
  })
})
