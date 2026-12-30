import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { playPopovers } from '@/test/popovers'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'

function show(path: string, viewer: 'owner' | 'other' | 'guest' = 'owner', unsupported?: number) {
  const node = createTestNode({ chart: 'sample' })
  const calls: string[] = []
  const client = createApiClient(async request => {
    const endpoint = new URL(request.url).pathname
    if (endpoint.includes('/draft')) calls.push(request.method + ' ' + endpoint)
    if (unsupported && endpoint.endsWith('/draft')) return Response.json({ error: 'No draft' }, { status: unsupported })
    if (unsupported && endpoint === '/api/about') return Response.json({ capabilities: ['orgChart', 'talkCustodyChanges'] })
    const response = await node.handle(request)
    if (endpoint === '/api/me' && viewer !== 'owner') {
      const me = await response.json()
      return Response.json(viewer === 'guest' ? { ...me, guest: { org: 'acme', member: 'me' } }
        : { ...me, orgs: me.orgs.map((org: object) => ({ ...org, isRoot: false })) })
    }
    return response
  })
  const { history } = renderApp({ path, node, client, enrolled: true })
  return { calls, history, user: userEvent.setup() }
}

const button = (name: string) => screen.findByRole('button', { name })

it.each([404, 403])('only offers the older owner control for a missing route (HTTP %i)', async status => {
  const { user, calls } = show('/org/acme/app', 'owner', status)
  await user.click(await button('Settings of App'))
  await button('Back to chart')
  const name = 'Who may write to its agents'
  if (status === 404) expect(await screen.findByRole('region', { name })).toBeVisible()
  else expect(screen.queryByRole('region', { name })).toBeNull()
  expect(calls).toEqual(['GET /api/orgs/acme/draft'])
})

it('keeps a chart edit, a setting and another chart edit in one ordered list, asking before leaving', async () => {
  const { user, history, calls } = show('/org')
  await user.click(await button('Change the organization'))
  await user.click(await button('Take App lead out of the team'))
  await user.click(await button('Change the parent team or head of App'))
  await user.click(await button('Settings of App'))
  const field = await screen.findByRole('textbox', { name: 'Name' })
  await user.clear(field)
  await user.type(field, 'Mobile')
  expect(await screen.findByRole('heading', { name: 'App settings' })).toBeVisible()
  await user.click(await button('Close settings'))
  expect(await screen.findByText('2 changes')).toBeVisible()
  await user.click(await button('Add to Mobile'))
  await user.click(await button('Subteam'))
  await user.type(await screen.findByLabelText('Team name'), 'Tools')
  await user.click(await button('Add'))
  expect(await screen.findByText('3 changes')).toBeVisible()
  expect(calls).toEqual(['GET /api/orgs/acme/draft'])
  act(() => history.push('/settings'))
  await user.click(await button('Keep editing'))
  await waitFor(() => expect(history.location.pathname).toBe('/org'))
  await user.click(await button('Check'))
  const sheet = within(await screen.findByRole('dialog', { name: 'Check the changes' }))
  expect(sheet.getByText(/Take App lead/)).toBeVisible()
  expect(sheet.getByText(/Rename the team App/)).toBeVisible()
  expect(sheet.getByText(/Add the team Tools/)).toBeVisible()
  expect(calls.every(call => !call.endsWith('/approve'))).toBe(true)
})

it('opens one settings panel from the page gear and drops only the changes of that visit', async () => {
  playPopovers()
  const { user, calls } = show('/org/acme/app')
  const gear = await button('Settings of App')
  expect(calls).toHaveLength(0)
  expect(screen.getAllByRole('button', { name: 'Settings of App' })).toHaveLength(1)
  await user.click(gear)
  await user.type(await screen.findByRole('textbox', { name: 'Name' }), 's')
  const count = await button('1 change')
  await user.click(count)
  act(() => document.getElementById(count.getAttribute('popovertarget')!)?.showPopover())
  await user.click(await button('Discard changes'))
  const notice = await screen.findByRole('alertdialog')
  await user.click(within(notice).getByRole('button', { name: 'Discard changes' }))
  expect(await button('Settings of App')).toBeVisible()
  expect(screen.queryByRole('button', { name: 'Check' })).toBeNull()
  expect(calls).toEqual(['GET /api/orgs/acme/draft'])
})

it.each(['other', 'guest'] as const)('keeps the gear and draft read away from nonowners (%s)', async viewer => {
  const { calls } = show('/org/acme/app', viewer)
  if (viewer === 'guest') {
    await screen.findByRole('heading', { level: 1 })
    expect(screen.queryByRole('navigation', { name: 'Pages of App' })).toBeNull()
  } else await screen.findByRole('navigation', { name: 'Pages of App' })
  expect(screen.queryByRole('button', { name: 'Settings of App' })).toBeNull()
  expect(calls).toHaveLength(0)
})

it('returns to the invalid team name when Check is pressed from Agents', async () => {
  const { user } = show('/org/acme/app')
  await user.click(await button('Settings of App'))
  const field = await screen.findByRole('textbox', { name: 'Name' })
  await user.clear(field)
  await user.type(field, 'Mobile')
  await user.clear(field)
  await user.click(screen.getByRole('tab', { name: 'Agents' }))
  await user.click(await button('Check'))
  expect(screen.getByRole('tab', { name: 'Basics' })).toHaveAttribute('aria-selected', 'true')
  expect(screen.getByRole('textbox', { name: 'Name' })).toHaveFocus()
  expect(screen.queryByRole('dialog', { name: 'Check the changes' })).toBeNull()
})
