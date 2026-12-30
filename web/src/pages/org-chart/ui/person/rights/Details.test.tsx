import { act, fireEvent, screen, within } from '@testing-library/react'
import { createApiClient } from '@/api/client'
import { agentPermissions, ownerPermissions } from '@/test/permissions'
import { refreshQueries, renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { warmUnitPages } from '@/test/warmPages'

beforeAll(() => warmUnitPages())

const path = '/api/orgs/acme/permissions/agent/app-lead'
const answer = () => Response.json(agentPermissions)

function open({ offered = true, guest = false, locale = 'en', read = answer, owner = false }: {
  offered?: boolean; guest?: boolean; locale?: 'en' | 'ja'; read?: () => Response; owner?: boolean
} = {}) {
  const node = createTestNode({ chart: 'sample', ...(guest ? { guest: { member: 'carol', label: 'Carol' } } : {}) })
  const asked = vi.fn((_: string) => read())
  const client = createApiClient(async (request) => {
    const url = new URL(request.url, 'http://mock.local')
    if (url.pathname.includes('/permissions/')) return asked(request.method + ' ' + url.pathname)
    const response = await node.handle(request)
    if (owner && url.pathname === '/api/orgs/acme/chart') return Response.json({ ...await response.json(), viewer: 'alice' })
    if (url.pathname !== '/api/about' || !offered) return response
    const data = await response.json()
    return Response.json({ ...data, capabilities: [...data.capabilities, 'orgPermissions'] })
  })
  const address = owner ? '/org/acme/product?person=alice' : '/org/acme/app?person=app-lead'
  const { history } = renderApp({ path: address, node, client, enrolled: true, locale, retryDelays: [0] })
  return { asked, history }
}

describe('the owner reads one member’s permissions', () => {
  it('keeps scopes for custody, KPIs, nested delegations and device refusals distinct', async () => {
    open({ owner: true, read: () => Response.json(ownerPermissions) })
    const org = await screen.findByRole('button', { name: /Manage the organization/ })
    const part = within(screen.getByRole('region', { name: 'Permissions' }))
    expect(part.getByRole('button', { name: /Team changes/ })).toHaveAttribute('aria-expanded', 'false')
    fireEvent.click(org)
    expect(part.getByText(/visits · Used by a plan or target/)).toBeVisible()
    expect(part.getByText(/Also ends delegation for App for iPhone/)).toBeVisible()
    expect(part.getAllByText(/Requires the terminal/)).toHaveLength(2)
    fireEvent.click(part.getByRole('button', { name: /Requests and tasks/ }))
    expect(part.getByText(/Choice only · Stand-in/)).toBeVisible()
    expect(part.getByText(/With text · File key · Stand-in/)).toBeVisible()
    expect(part.getByText(/Hardware key · Team owner/)).toBeVisible()
  })

  it('opens team changes, names all three levels and shows no refusal for an empty group', async () => {
    const { asked } = open()
    const change = await screen.findByRole('button', { name: /Team changes/ })
    expect(change).toHaveAttribute('aria-expanded', 'true')
    const part = within(screen.getByRole('region', { name: 'Permissions' }))
    expect(part.getAllByText('No information')).toHaveLength(2)
    expect(part.getAllByRole('img', { name: 'Can' })).toHaveLength(2)
    expect(part.getAllByRole('img', { name: 'Cannot' })).toHaveLength(2)
    expect(part.getByText('Needs approval')).toBeVisible()
    expect(part.getByText('Weekly total limit · $80')).toBeVisible()
    expect(part.getByText(/App · Weekly total limit \$80/)).toBeVisible()
    expect(part.getByText('Changes per day · 20')).toBeVisible()
    fireEvent.click(change)
    expect(change).toHaveAttribute('aria-expanded', 'false')
    const work = part.getByRole('button', { name: /Requests and tasks/ })
    fireEvent.click(work)
    expect(work).toHaveAttribute('aria-expanded', 'true')
    expect(part.getByText('Send a request')).toBeVisible()
    expect(asked.mock.calls).toEqual([['GET ' + path]])
  })

  it('uses the Japanese groups and marks a hold separately', async () => {
    open({ locale: 'ja' })
    expect(await screen.findByRole('button', { name: /チームの変更.*一部は承認が必要/ })).toBeVisible()
    expect(screen.getByText('承認が必要')).toBeVisible()
    expect(screen.queryByRole('button', { name: '変更' })).toBeNull()
  })

  it('does not ask when the hosted viewer is sent to the inbox', async () => {
    const { asked } = open({ guest: true })
    await screen.findByRole('heading', { level: 1 })
    expect(screen.queryByRole('region', { name: 'Permissions' })).toBeNull()
    expect(asked).not.toHaveBeenCalled()
  })

  it('keeps the short summary on an older node without asking', async () => {
    const { asked } = open({ offered: false })
    await screen.findByRole('region', { name: 'Permissions' })
    expect(screen.queryByRole('button', { name: /Team changes/ })).toBeNull()
    expect(asked).not.toHaveBeenCalled()
  })

  it.each([403, 404, 503])('clears an answer after a %i, with no guess or automatic retry', async (status) => {
    const read = vi.fn(answer).mockImplementationOnce(answer).mockImplementationOnce(() => Response.json({}, { status }))
    open({ read })
    await screen.findByText('Needs approval')
    await refreshQueries(['org-permissions'])
    await screen.findByText('Permissions could not be read.')
    expect(screen.queryByText('Needs approval')).toBeNull()
    expect(screen.queryByText(/it holds no key/)).toBeNull()
    expect(read).toHaveBeenCalledTimes(2)
    fireEvent.click(screen.getByRole('button', { name: 'Try again' }))
    await screen.findByText('Needs approval')
  })

  it('never shows a previous agent’s answer on a person’s page', async () => {
    const { history, asked } = open()
    await screen.findByText('Needs approval')
    await act(async () => history.push('/org/acme/product?person=alice'))
    await screen.findByText('Permissions could not be read.')
    expect(asked).toHaveBeenLastCalledWith('GET /api/orgs/acme/permissions/person/alice')
    expect(screen.queryByText('Needs approval')).toBeNull()
  })
})
