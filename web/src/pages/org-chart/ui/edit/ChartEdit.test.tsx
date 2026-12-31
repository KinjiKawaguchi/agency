import type { OrgChart } from '@/api/clientApi'
import { act, fireEvent, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { currentQueryClient, refreshQueries, renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'

function show(override?: Record<string, unknown>, empty = false) {
  const user = userEvent.setup()
  const node = createTestNode({ chart: 'sample' })
  const reads: string[] = []
  const api = createApiClient(async (request) => {
    const path = new URL(request.url, 'http://mock.local').pathname
    if (path.includes('/draft')) reads.push(request.method + ' ' + path)
    const response = await node.handle(request)
    if (empty && path.endsWith('/chart')) return Response.json({ ...(await response.json()), units: [], members: [], seats: [], head: undefined, viewer: undefined })
    if (!override || !path.endsWith('/draft')) return response
    const base = await response.json()
    return Response.json({ ...base, definition: { ...base.definition, ...override } })
  })
  const { history } = renderApp({ path: '/org', node, client: api, enrolled: true })
  return { user, reads, history }
}

const button = (name: string) => screen.findByRole('button', { name })

it('reads a base only on entering, adds to a new team and undoes the dependent edit without writing', async () => {
  const { user, reads } = show()
  const open = await button('Change the organization')
  expect(reads).toEqual([])
  await user.click(open)
  await user.click(await button('Add to Development'))
  await user.click(await button('Subteam'))
  await user.type(await screen.findByLabelText('Team name'), 'Mobile')
  await user.click(await button('Add'))
  await user.click(await button('Add to Mobile'))
  await user.click(await button('Agent'))
  await user.type(await screen.findByLabelText('Name'), 'Writer')
  await user.type(await screen.findByLabelText('Job'), 'Write tests')
  await user.click(await button('Add'))
  expect(await screen.findByText('2 changes')).toBeVisible()
  await user.click(await button('Undo adding Mobile'))
  expect(screen.queryByText('Writer')).toBeNull()
  await user.click(await button('Finish editing'))
  expect(reads).toEqual(['GET /api/orgs/acme/draft'])
})

it('lets the keyboard move a team and return it to its parent, without moving it under itself', async () => {
  const { user } = show()
  await user.click(await button('Change the organization'))
  await user.click(await button('Move App'))
  const menu = within(await screen.findByRole('dialog', { name: 'Move App' }))
  expect(menu.queryByText('App for iPhone')).toBeNull()
  await user.click(menu.getByText('Studio'))
  expect(await screen.findByText('1 change')).toBeVisible()
  await user.click(await button('Move App'))
  await user.click(within(await screen.findByRole('dialog', { name: 'Move App' })).getByText('Development'))
  expect(screen.queryByText('1 change')).toBeNull()
})

it('shares the move with drag and drop, leaves the work in the org and marks a removal until it is undone', async () => {
  const { user } = show()
  await user.click(await button('Change the organization'))
  const grip = await button('Move App lead')
  const to = (await button('Add to Studio')).closest('.chart-tools') as HTMLElement
  const dataTransfer = { setData: () => undefined }
  fireEvent.dragStart(grip, { dataTransfer })
  fireEvent.dragOver(to, { dataTransfer })
  expect(to).toHaveAttribute('data-over')
  fireEvent.drop(to, { dataTransfer })
  expect(await screen.findByText('Moved')).toBeVisible()
  for (const name of ['App', 'Studio']) {
    const target = (await button('Add to ' + name)).closest('.chart-tools')
    expect(target).toHaveTextContent('Changed')
  }
  await user.click(await button('Move App lead'))
  await user.click(within(await screen.findByRole('dialog', { name: 'Move App lead' })).getByText('App'))
  expect(screen.queryByText('1 change')).toBeNull()
  await user.click(await button('Take App lead out of the team'))
  expect((await button('Add to App')).closest('.chart-tools')).toHaveTextContent('Changed')
  await user.click(await button('Check'))
  expect(await screen.findByText(/keep it in the organization without a team/)).toBeVisible()
  await user.click(await button('Cancel'))
  await user.click(await button('Bring App lead back'))
  expect(screen.queryByText('1 change')).toBeNull()
})

it('keeps the draft through a search, opening a team and declining to leave the chart', async () => {
  const { user, history, reads } = show()
  await user.click(await button('Change the organization'))
  await user.click(await button('Take App lead out of the team'))
  const search = screen.getByRole('searchbox')
  await user.type(search, 'Studio')
  await user.click(await button('Studio'))
  await waitFor(() => expect(history.location.pathname).toBe('/org/acme/studio'))
  await user.clear(search)
  expect(await button('Bring App lead back')).toBeInTheDocument()
  await user.click(await button('Finish editing'))
  expect(await button('Change the organization')).toBeVisible()
  expect(screen.queryByRole('button', { name: 'Bring App lead back' })).toBeNull()
  history.push('/settings')
  await user.click(await button('Keep editing'))
  expect(history.location.pathname).toBe('/org/acme/studio')
  expect(await screen.findByText('1 change')).toBeInTheDocument()
  await user.click(await button('About “Discard the changes?”'))
  await user.click(await button('Discard changes'))
  const discard = await screen.findByRole('dialog', { name: 'Discard the changes?' })
  await user.click(within(discard).getByRole('button', { name: 'Discard changes' }))
  expect(await button('Change the organization')).toBeVisible()
  expect(screen.queryByText('1 change')).toBeNull()
  expect(reads).toHaveLength(1)
})

it.each([
  ['wrong organization', { org: 'other' }],
  ['wrong shape', { shape: 1 }],
  ['unknown fields in a participant map', { units: [{ id: 'one', label: 'One', team: { node: 'n', participants: { agent: 42 } } }] }],
  ['stale version', { version: 9999 }],
] as const)('leaves the chart readable with no editing on a %s', async (reason, override) => {
  const { user } = show(override)
  await user.click(await button('Change the organization'))
  expect(await screen.findByText(reason === 'stale version' ? /organization has changed/ : /could not give the organization/)).toBeVisible()
  expect(screen.queryByRole('button', { name: 'Add to Development' })).toBeNull()
  expect(await button('Development')).toBeEnabled()
})

it('can start with a first team on an empty chart', async () => {
  const { user } = show({ units: [], people: [], agents: [], seats: [] }, true)
  await user.click(await button('Change the organization'))
  await user.click(await button('Add to Acme'))
  await user.type(await screen.findByLabelText('Team name'), 'Mobile')
  await user.click(await button('Add'))
  expect(await button('Add to Mobile')).toBeInTheDocument()
})

it('keeps local changes when the chart is refreshed, and stops editing when it advances', async () => {
  const { user, reads } = show()
  await user.click(await button('Change the organization'))
  await user.click(await button('Take App lead out of the team'))
  await refreshQueries(['org-chart', 'acme'])
  expect(await button('Bring App lead back')).toBeInTheDocument()
  act(() => currentQueryClient().setQueryData<OrgChart>(['org-chart', 'acme'], (chart) =>
    chart && { ...chart, version: chart.version + 1, units: [], members: [] }))
  expect(await screen.findByText(/organization has changed/)).toBeVisible()
  expect(screen.queryByRole('button', { name: 'Add to Acme' })).toBeNull()
  expect(await screen.findByText('1 change')).toBeVisible()
  await user.click(await button('Finish editing'))
  expect(await button('Change the organization')).toBeVisible()
  expect(await screen.findByText('1 change')).toBeVisible()
  expect(reads).toHaveLength(1)
})

describe('an organization that changed elsewhere while nothing is edited', () => {
  /** The settings of App, open, and a way to give the node a newer version of the organization: of its chart, and of its draft unless that is behind. */
  async function open() {
    const user = userEvent.setup()
    const node = createTestNode({ chart: 'sample' })
    const newer = { chart: 0, draft: 0 }
    const reads: string[] = []
    const client = createApiClient(async (request) => {
      const path = new URL(request.url, 'http://mock.local').pathname
      const response = await node.handle(request)
      if (path === '/api/orgs/acme/chart') {
        const chart = await response.json() as OrgChart
        return Response.json({ ...chart, version: chart.version + newer.chart })
      }
      if (path !== '/api/orgs/acme/draft') return response
      reads.push(path)
      const base = await response.json()
      return Response.json({ ...base, definition: { ...base.definition, version: base.definition.version + newer.draft } })
    })
    renderApp({ path: '/org/acme/app', node, client, enrolled: true })
    await user.click(await button('Settings of App'))
    await screen.findByRole('textbox', { name: 'Name' })
    const change = async (next: typeof newer) => {
      Object.assign(newer, next)
      await act(() => refreshQueries(['org-chart', 'acme']))
    }
    return { user, reads, change }
  }

  it('is read again by its settings, which can then be changed', async () => {
    const { user, reads, change } = await open()
    await change({ chart: 1, draft: 1 })
    await waitFor(() => expect(reads).toHaveLength(2))
    await user.type(await screen.findByRole('textbox', { name: 'Name' }), 's')
    expect(await screen.findByText('1 change')).toBeVisible()
    expect(screen.queryByText(/organization has changed/)).toBeNull()
    expect(reads).toHaveLength(2)
  })

  it('is asked for once for each version where the draft of the node is behind, and the settings say so', async () => {
    const { reads, change } = await open()
    await change({ chart: 1, draft: 0 })
    await waitFor(() => expect(reads).toHaveLength(2))
    // Long enough for many more reads, were each answer followed by one.
    await act(() => new Promise((resolve) => setTimeout(resolve, 300)))
    expect(screen.getAllByText(/organization has changed/).length).toBeGreaterThan(0)
    await change({ chart: 1, draft: 0 })
    expect(reads).toHaveLength(2)
    await change({ chart: 2, draft: 2 })
    expect(await screen.findByRole('textbox', { name: 'Name' })).toBeVisible()
    expect(reads).toHaveLength(3)
  })

  it('is not read again over an edit', async () => {
    const { user, reads, change } = await open()
    await user.type(screen.getByRole('textbox', { name: 'Name' }), 's')
    await screen.findByText('1 change')
    await change({ chart: 1, draft: 1 })
    expect((await screen.findAllByText(/organization has changed/)).length).toBeGreaterThan(0)
    expect(screen.getByText('1 change')).toBeVisible()
    expect(reads).toHaveLength(1)
  })
})

it('does not offer a cyclic destination from an invalid base', async () => {
  const units = [
    { id: 'app', label: 'App' },
    { id: 'dev', label: 'Development', parent: 'studio' },
    { id: 'studio', label: 'Studio', parent: 'dev' },
  ]
  const { user } = show({ units })
  await user.click(await button('Change the organization'))
  await user.click(await button('Move App'))
  const menu = within(await screen.findByRole('dialog', { name: 'Move App' }))
  expect(menu.queryByText('Studio')).toBeNull()
  expect(menu.queryByText('Development')).toBeNull()
})

it('shows the hardware warning on the seat row before asking the node about a rename', async () => {
  const { user, reads } = show()
  await user.click(await button('Change the organization'))
  const rename = (await screen.findAllByRole('button', { name: /^Rename / }))[0]!
  await user.click(rename)
  const field = await screen.findByLabelText('Name or role')
  await user.clear(field)
  await user.type(field, 'Planning')
  await user.click(await button('Change'))
  const row = (await screen.findByText('Planning')).closest('.chart-tools') as HTMLElement
  expect(within(row).getByRole('img', { name: /hardware/ })).toBeVisible()
  expect(reads).toHaveLength(1)
})

it('warns in the crossed-out row before asking to take an agent out of a budgeted unit', async () => {
  const { user, reads } = show({ units: [{ id: 'app', label: 'App', weeklyBudgetUsd: 100 }] })
  await user.click(await button('Change the organization'))
  await user.click(await button('Take App lead out of the team'))
  const row = (await button('Bring App lead back')).closest('.chart-tools') as HTMLElement
  expect(within(row).getByRole('img', { name: /hardware/ })).toBeVisible()
  expect(reads).toHaveLength(1)
})

it('adds an unclaimed seat and a head from elsewhere with both changes named for review', async () => {
  const { user } = show()
  await user.click(await button('Change the organization'))
  await user.click(await button('Add to Development'))
  await user.click(await button('Member'))
  await user.type(await screen.findByLabelText('Name or role'), 'Planning')
  await user.click(await button('Add'))
  await user.click(await button('Add to Studio'))
  await user.click(await screen.findByText('Head', { selector: '.chart-menu span' }))
  await user.click(await screen.findByText('App lead', { selector: '.chart-menu span' }))
  await user.click(await button('Check'))
  expect(await screen.findByText(/Add the unclaimed seat Planning/)).toBeVisible()
  expect(screen.getByText(/Make App lead .* the head of Studio/)).toBeVisible()
  expect(screen.getByText(/device that keeps its key in hardware/)).toBeVisible()
})

it('keeps a head serving two teams when it moves, with its new place on the other team’s copy', async () => {
  const { user } = show()
  await user.click(await button('Change the organization'))
  await user.click(await button('Move Development lead'))
  await user.click(within(await screen.findByRole('dialog', { name: 'Move Development lead' })).getByText('Studio'))
  const copy = document.querySelector('[data-person="dev-lead"][data-unit="web"]')
  expect(copy?.querySelector('.unit-badge')).toHaveAttribute('title', 'Sits in Studio, and is the head here too')
  await user.click(await button('Change the parent team or head of Web'))
  await user.click(within(await screen.findByRole('dialog', { name: 'Change the parent team or head of Web' })).getByText('Head'))
  await user.click(await screen.findByText('App lead', { selector: '.chart-menu span' }))
  expect(document.querySelector('[data-person="dev-lead"][data-unit="web"]')).toBeNull()
  await user.click(await button('Undo changing App lead'))
  expect(document.querySelector('[data-person="dev-lead"][data-unit="web"]')).toBeInTheDocument()
})

it('never reuses an open draft for another organization and keeps it through a change of address', async () => {
  const user = userEvent.setup()
  const node = createTestNode({ chart: 'sample', moreOrgs: true })
  const { history } = renderApp({ path: '/org', node, enrolled: true })
  const own = within(await screen.findByRole('region', { name: 'Acme' }))
  await user.click(await button('Change the organization'))
  await user.click(await own.findByRole('button', { name: 'Take App lead out of the team' }))
  history.push('/org/lab')
  await waitFor(() => expect(history.location.pathname).toBe('/org/lab'))
  expect(await screen.findByText('1 change')).toBeInTheDocument()
  expect(own.getByRole('button', { name: 'Bring App lead back' })).toBeInTheDocument()
  expect(within(screen.getByRole('region', { name: 'Lab' })).queryByRole('button', { name: /^(Bring|Take|Add) / })).toBeNull()
  history.push('/org?page=history')
  await user.click(await button('Keep editing'))
  expect(await screen.findByText('1 change')).toBeInTheDocument()
})
