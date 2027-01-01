import { act, fireEvent, screen, waitFor, within } from '@testing-library/react'
import { createApiClient } from '@/api/client'
import { agentPermissions, ownerPermissions } from '@/test/permissions'
import { refreshQueries, renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { warmUnitPages } from '@/test/warmPages'

beforeAll(() => warmUnitPages())

const path = '/api/orgs/acme/permissions/agent/app-lead'
const answer = () => Response.json(agentPermissions)

function open({ offered = true, guest = false, locale = 'en', read = answer, owner = false }: {
  offered?: boolean; guest?: boolean; locale?: 'en' | 'ja'; read?: () => Response | Promise<Response>; owner?: boolean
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
    expect(org).toHaveTextContent('Whole organization')
    expect(part.getByText('Organization measures · visits')).toHaveTextContent('Measures in use can’t be removed')
    expect(part.getByText('End a delegation · App')).toHaveTextContent('App for iPhone')
    expect(part.getByText('Approve in the terminal')).toBeVisible()
    expect(part.getByText('Recovery key')).toHaveTextContent('Already set')
    fireEvent.click(part.getByRole('button', { name: /Requests and tasks/ }))
    expect(part.getByText(/Choice only/)).toBeVisible()
    expect(part.getByText(/With text · File key/)).toBeVisible()
    expect(part.getByText(/Hardware key/)).toBeVisible()
  })

  it('keeps different decisions for team and measure approvals on separate rows', async () => {
    const groups = ownerPermissions.groups.map((group) => ({
      ...group,
      lines: group.lines.map((line) => line.action === 'approveHeldKpi' ? { ...line, level: 'can', rule: 'rootNode' } : line),
    }))
    open({ owner: true, read: () => Response.json({ ...ownerPermissions, groups }) })
    fireEvent.click(await screen.findByRole('button', { name: /Manage the organization/ }))
    const team = screen.getByText('Approve a pending team change from a device')
    const measure = screen.getByText('Approve a pending new measure from a device')
    expect(team.nextElementSibling).toHaveAttribute('aria-label', 'Cannot')
    expect(team).toHaveTextContent('Approve in the terminal')
    expect(measure.nextElementSibling).toHaveAttribute('aria-label', 'Can')
    expect(measure).not.toHaveTextContent('Approve in the terminal')
  })

  it('opens team changes, names all three levels and shows no refusal for an empty group', async () => {
    const { asked } = open()
    const change = await screen.findByRole('button', { name: /Team changes/ })
    expect(change).toHaveAttribute('aria-expanded', 'true')
    const part = within(screen.getByRole('region', { name: 'Permissions' }))
    expect(part.getAllByText('No information')).toHaveLength(2)
    expect(part.getAllByRole('img', { name: 'Can' })).toHaveLength(6)
    expect(part.getAllByRole('img', { name: 'Cannot' })).toHaveLength(1)
    expect(part.getAllByText('Needs approval')).toHaveLength(5)
    expect(part.getByText('Weekly budget')).toHaveTextContent('Up to $80 total')
    const limits = part.getByRole('button', { name: 'Limits' })
    expect(limits).toHaveAttribute('aria-expanded', 'false')
    expect(part.getByText('Changes per day')).not.toBeVisible()
    fireEvent.click(limits)
    expect(part.getByText('Weekly total limit').nextElementSibling).toHaveTextContent('$80')
    expect(part.getByText('Changes per day').nextElementSibling).toHaveTextContent('20')
    expect(part.getByText('1–3')).toBeVisible()
    expect(part.getByText('Removable agents').nextElementSibling).toBeVisible()
    fireEvent.click(change)
    expect(change).toHaveAttribute('aria-expanded', 'false')
    const work = part.getByRole('button', { name: /Requests and tasks/ })
    fireEvent.click(work)
    expect(work).toHaveAttribute('aria-expanded', 'true')
    expect(part.getByText('Send a request')).toBeVisible()
    expect(asked.mock.calls).toEqual([['GET ' + path]])
  })

  it('draws permissions as a shield with a check, and what a member may see as an eye', async () => {
    open()
    await screen.findByRole('button', { name: /Team changes/ })
    const drawn = [...screen.getByRole('region', { name: 'Permissions' }).querySelectorAll('use')].map((use) => use.getAttribute('href'))
    expect(drawn[0]).toBe('#i-permissions')
    expect(drawn).toContain('#i-view')
  })

  it('uses the Japanese groups and marks a hold separately', async () => {
    open({ locale: 'ja' })
    expect(await screen.findByRole('button', { name: /チームの変更.*一部は承認が必要/ })).toBeVisible()
    const part = within(screen.getByRole('region', { name: '権限' }))
    expect(part.getByText(/任された変更・2027年3月31日まで/)).toBeVisible()
    expect(part.getByText('合計 $80まで')).toBeVisible()
    const rows = part.getAllByRole('listitem').map((item) => item.textContent)
    const start = rows.findIndex((row) => row?.startsWith('エージェントの追加、変更'))
    expect(rows.slice(start, start + 4)).toEqual(['エージェントの追加、変更', 'サブチームの追加、変更', '週次予算合計 $80まで', '目標'])
    expect(part.getByText('1回に4件以上')).toBeVisible()
    for (const name of ['メンバーの招待', 'ブラウザやアプリの登録', 'ほかの相手に変更を任せる', '組織で使っていないノードへの移動', 'まとめて削除']) {
      expect(part.getByText(name).nextElementSibling).toHaveTextContent('承認が必要')
    }
    for (const name of ['エージェントの追加、変更', 'サブチームの追加、変更', '目標', '未参加のメンバーの追加、変更', 'エージェントや未参加のメンバーの削除']) {
      expect(part.getByText(name).nextElementSibling).toHaveAttribute('aria-label', 'できる')
    }
    expect(part.getByText('Appの名前と責任者').nextElementSibling).toHaveAttribute('aria-label', 'できない')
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

  it.each(['first read', 'refresh'])('shows neither a failure nor stale permissions while retrying a failed %s', async (stage) => {
    let finish!: (value: Response) => void
    const pending = new Promise<Response>((resolve) => { finish = resolve })
    const read = vi.fn<() => Response | Promise<Response>>(() => pending)
    if (stage === 'refresh') read.mockImplementationOnce(answer)
    read.mockImplementationOnce(() => new Response(null, { status: 503 }))
    open({ read })
    if (stage === 'refresh') {
      await screen.findByText('Remove in bulk')
      await refreshQueries(['org-permissions'])
    }
    const retry = await screen.findByRole('button', { name: 'Try again' })
    fireEvent.click(retry)
    await waitFor(() => expect(retry).not.toBeInTheDocument())
    expect(screen.queryByText('Permissions could not be read.')).toBeNull()
    expect(screen.queryByText('Remove in bulk')).toBeNull()
    expect(read).toHaveBeenCalledTimes(stage === 'refresh' ? 3 : 2)
    await act(async () => finish(answer()))
    await screen.findByText('Remove in bulk')
  })

  it.each([403, 404, 503])('clears an answer after a %i, with no guess or automatic retry', async (status) => {
    const read = vi.fn(answer).mockImplementationOnce(answer).mockImplementationOnce(() => Response.json({}, { status }))
    open({ read })
    await screen.findByText('Remove in bulk')
    await refreshQueries(['org-permissions'])
    await screen.findByText('Permissions could not be read.')
    expect(screen.queryAllByText('Needs approval')).toHaveLength(0)
    expect(screen.queryByText(/it holds no key/)).toBeNull()
    expect(read).toHaveBeenCalledTimes(2)
    fireEvent.click(screen.getByRole('button', { name: 'Try again' }))
    await screen.findByText('Remove in bulk')
  })

  it('never shows a previous agent’s answer on a person’s page', async () => {
    const { history, asked } = open()
    await screen.findByText('Remove in bulk')
    await act(async () => history.push('/org/acme/product?person=alice'))
    await screen.findByText('Permissions could not be read.')
    expect(asked).toHaveBeenLastCalledWith('GET /api/orgs/acme/permissions/person/alice')
    expect(screen.queryAllByText('Needs approval')).toHaveLength(0)
  })
})
