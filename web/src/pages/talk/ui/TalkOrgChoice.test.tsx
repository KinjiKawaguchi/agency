import listSample from '../../../../../testdata/conversation-list.sample.json' with { type: 'json' }
import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'

const json = (body: unknown) => new Response(JSON.stringify(body), { headers: { 'content-type': 'application/json' } })
const isList = (request: Request) => new URL(request.url, 'http://mock.local').pathname === '/api/conversations'

/** The sample list of one org, and one agent of a second org of the same account. */
function twoOrgs() {
  const node = createTestNode({ conversations: true, moreOrgs: true })
  const labAgent = { ...listSample.agents[0], org: 'lab', team: 'research', teamLabel: 'Research', talkWith: 'scout', label: 'Scout' }
  const client = createApiClient(async (request) => (isList(request) ? json({ ...listSample, unavailable: [], agents: [...listSample.agents, labAgent] }) : node.handle(request)))
  return { node, client }
}

const rowNames = async () => within(await screen.findByRole('list', { name: 'Agents' })).getAllByRole('listitem').map((row) => within(row).getByText(/^(Lead|SWE 1|Designer|Scout)$/).textContent)

describe('the agents of an account that belongs to more than one org', () => {
  it('lists the agents of every org by default, each row saying whose team it is', async () => {
    const { node, client } = twoOrgs()
    renderApp({ path: '/talk', node, client, enrolled: true })
    expect(await rowNames()).toEqual(['Lead', 'SWE 1', 'Designer', 'Scout'])
    const scout = (await screen.findByRole('link', { name: 'Open the conversation with Scout' })).closest('li') as HTMLElement
    expect(within(scout).getByText('Team Lab / Research')).toBeInTheDocument()
  })

  it('narrows the list to the org chosen in the filter, keeps the choice when the screen is opened again, and goes back to every org in one step', async () => {
    const user = userEvent.setup()
    const { node, client } = twoOrgs()
    const first = renderApp({ path: '/talk', node, client, enrolled: true })
    await rowNames()
    await user.click(screen.getByRole('button', { name: 'Filter' }))
    await user.click(within(screen.getByRole('group', { name: 'Organizations' })).getByRole('button', { name: 'Lab' }))
    expect(await rowNames()).toEqual(['Scout'])
    first.unmount()

    renderApp({ path: '/talk', node, client, enrolled: true })
    expect(await rowNames()).toEqual(['Scout'])
    await user.click(await screen.findByRole('button', { name: 'Remove the organization filter Lab' }))
    expect(await rowNames()).toEqual(['Lead', 'SWE 1', 'Designer', 'Scout'])
  })

  it('keeps its choice for this screen alone: a choice made on another screen does not narrow it, and one made here narrows no other', async () => {
    const user = userEvent.setup()
    const { node, client } = twoOrgs()
    const first = renderApp({ path: '/talk', node, client, enrolled: true })
    await rowNames()
    await user.click(screen.getByRole('button', { name: 'Filter' }))
    await user.click(within(screen.getByRole('group', { name: 'Organizations' })).getByRole('button', { name: 'Lab' }))
    expect(await rowNames()).toEqual(['Scout'])
    const kept = Object.keys(window.localStorage).filter((key) => key.startsWith('agency.orgs.chosen.'))
    expect(kept.map((key) => key.split('.').at(-1))).toEqual(['talk'])
    first.unmount()

    const [talkKey] = kept
    window.localStorage.setItem(talkKey!.replace(/talk$/, 'inbox'), '["lab"]')
    window.localStorage.setItem(talkKey!.replace(/talk$/, 'members'), '["lab"]')
    window.localStorage.removeItem(talkKey!)
    renderApp({ path: '/talk', node, client, enrolled: true })
    expect(await rowNames()).toEqual(['Lead', 'SWE 1', 'Designer', 'Scout'])
  })
})
