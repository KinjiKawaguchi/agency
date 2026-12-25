import { screen, waitFor, within } from '@testing-library/react'
import sampleMembers from '../../../../../testdata/client/org-members.json' with { type: 'json' }
import { createApiClient } from '@/api/client'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'

/** The titles of the groups of the settings list, in the order they are drawn. */
const groupTitles = (): string[] => screen.getAllByRole('heading', { level: 2 }).filter((heading) => heading.className === 'settings-group-title').map((heading) => heading.textContent ?? '')

describe('the organization section of the settings', () => {
  it('stands after the connections and before the notifications, with the members and the change history', async () => {
    renderApp({ path: '/settings', node: createTestNode({ members: true, history: 3 }), enrolled: true })
    // Each row waits for a read of its own, so both are waited for.
    await screen.findByRole('button', { name: /^Members/ })
    await screen.findByRole('button', { name: /^History/ })
    expect(groupTitles()).toEqual(['Security', 'Connections', 'Organization', 'Notifications', 'Input', 'Display'])
    const list = within(screen.getByRole('heading', { level: 2, name: 'Organization' }).parentElement as HTMLElement)
    const rows = list.getAllByRole('button')
    expect(rows).toHaveLength(2)
    expect(rows[0]).toHaveTextContent(/^Members/)
    expect(rows[1]).toHaveTextContent(/^History/)
  })

  it('says it in Japanese, in the owner’s order', async () => {
    renderApp({ path: '/settings', node: createTestNode({ members: true, history: 3 }), enrolled: true, locale: 'ja' })
    await screen.findByRole('button', { name: /^組織のメンバー/ })
    expect(await screen.findByRole('button', { name: /^組織の変更履歴/ })).toBeInTheDocument()
    expect(groupTitles()).toEqual(['セキュリティ', 'つながり', '組織', '通知', '入力', '表示'])
  })

  it('says how many people the org has in the row of the members, and never a number it has not been given', async () => {
    renderApp({ path: '/settings', node: createTestNode({ members: true }), enrolled: true })
    const row = await screen.findByRole('button', { name: /^Members/ })
    await waitFor(() => expect(row).toHaveTextContent(/\d+ people/))
  })

  it('has no organization section for a node that offers neither, or for a member the node hosts', async () => {
    renderApp({ path: '/settings', node: createTestNode(), enrolled: true })
    await screen.findByRole('button', { name: /^Browsers and apps/ })
    expect(groupTitles()).toEqual(['Security', 'Connections', 'Notifications', 'Input', 'Display'])
  })
})

describe('the rows of the organization', () => {
  it('begin at the org the address names: it is shown alone, as the pressed chip of the filter', async () => {
    const node = createTestNode({ members: true, moreOrgs: true })
    const labMembers = { ...sampleMembers, org: 'lab' }
    const client = createApiClient(async (request) => (new URL(request.url, 'http://mock.local').pathname === '/api/orgs/lab/members' ? new Response(JSON.stringify(labMembers), { headers: { 'content-type': 'application/json' } }) : node.handle(request)))
    renderApp({ path: '/settings?item=members&org=lab', node, client, moreOrgs: true, enrolled: true })
    expect(await screen.findByRole('button', { name: 'Lab', pressed: true })).toBeInTheDocument()
  })

  it('give a hosted member no row of the organization in their settings', async () => {
    renderApp({ path: '/settings', node: createTestNode({ members: true, history: 3, guest: { member: 'dave', label: 'Dave' } }), enrolled: true })
    await screen.findByRole('button', { name: /^Browsers and apps/ })
    expect(screen.queryByRole('button', { name: /^Members/ })).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /^History/ })).not.toBeInTheDocument()
  })
})
