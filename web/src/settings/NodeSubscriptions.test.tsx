import { render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '../api/client'
import { renderApp } from '../test/render'
import { createTestNode } from '../test/testDevice'
import { TabProviders } from '../units/tabs/tasks/TabProviders'
import { NodeSubscriptions } from './rows/NodeSubscriptions'

const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })
const isMe = (request: Request): boolean => new URL(request.url, 'http://mock.local').pathname === '/api/me'

/** The node, with what it says in `funding` of the viewer changed by `change`. */
function withFunding(change: (funding: unknown[]) => unknown[]) {
  const node = createTestNode({})
  const client = createApiClient(async (request) => {
    const answer = await node.handle(request)
    if (!isMe(request)) return answer
    const me = (await answer.json()) as { funding: unknown[] }
    return json({ ...me, funding: change(me.funding) }, answer.status)
  })
  return { node, client }
}

const section = async (): Promise<HTMLElement> => (await screen.findByRole('heading', { level: 3, name: /^(Subscriptions|契約)$/ })).closest('section') as HTMLElement

describe('the subscriptions in the home node’s row of the settings', () => {
  it('draws each source the node gives with the windows it gave, weekly first, and no window it did not give', async () => {
    renderApp({ path: '/settings?item=node', node: createTestNode({}), enrolled: true })
    const subs = within(await section())
    const personal = within(subs.getByRole('heading', { level: 3, name: 'Personal plan' }).closest('.sub-card') as HTMLElement)
    expect(personal.getAllByRole('meter')).toHaveLength(2)
    expect(personal.getByText('Weekly window')).toBeInTheDocument()
    expect(personal.getByText('Five-hour window')).toBeInTheDocument()
    expect(personal.getByText('Subscription')).toBeInTheDocument()
    expect(personal.getAllByText(/window$/).map((one) => one.textContent)).toEqual(['Weekly window', 'Five-hour window'])
    const lab = within(subs.getByRole('heading', { level: 3, name: 'Lab plan' }).closest('.sub-card') as HTMLElement)
    expect(lab.getAllByRole('meter')).toHaveLength(1)
    expect(lab.queryByText(/has not started/)).not.toBeInTheDocument()
  })

  it('says what the pace comes to and when the window resets with the time left, and what it means', async () => {
    renderApp({ path: '/settings?item=node', node: createTestNode({}), enrolled: true })
    const subs = within(await section())
    const personal = within(subs.getByRole('heading', { name: 'Personal plan' }).closest('.sub-card') as HTMLElement)
    expect(personal.getByText('Will run out')).toBeInTheDocument()
    expect(personal.getByText('On pace')).toBeInTheDocument()
    expect(personal.getAllByText(/^Resets .+ \(.+ left\)$/)).toHaveLength(2)
    expect(personal.getByText(/^Resets .+ \((3 days|2 days 23 hours) left\)$/)).toBeInTheDocument()
    expect(personal.getByText('About 91% by the reset')).toBeInTheDocument()
    expect(personal.getByText(/^Expected to reach 100% at [A-Z][a-z]{2} \d{1,2}, \d{1,2}:\d{2}/)).toBeInTheDocument()
    expect(personal.queryByText(/123/)).not.toBeInTheDocument()
    expect(personal.getByText('At this pace the window is used up around the reset.')).toBeInTheDocument()
    expect(personal.getByText('The limit is reached before the reset, and every agent on this source stops until then.')).toBeInTheDocument()
  })

  it('draws no tick where the node gave no threshold, which is every source here', async () => {
    renderApp({ path: '/settings?item=node', node: createTestNode({}), enrolled: true })
    await section()
    expect(document.querySelector('.settings-subs .gauge .limit')).toBeNull()
    expect(screen.queryByText(/^Threshold /)).not.toBeInTheDocument()
  })

  it('says there are none, and draws no count, when the node gives no source', async () => {
    const { node, client } = withFunding(() => [])
    renderApp({ path: '/settings?item=node', node, client, enrolled: true })
    const subs = within(await section())
    expect(subs.getByText('This node has no subscriptions to show.')).toBeInTheDocument()
    expect(subs.queryByRole('heading', { level: 3, name: /Plan/ })).not.toBeInTheDocument()
    expect(subs.queryByText(/\b0\b/)).not.toBeInTheDocument()
  })

  it('draws the heading with bars where the numbers go while the node has not answered, and no 0', async () => {
    const client = createApiClient(() => new Promise<Response>(() => undefined))
    render(
      <TabProviders client={client}>
        <NodeSubscriptions />
      </TabProviders>,
    )
    const subs = within(await section())
    expect(document.querySelector('.settings-subs [aria-busy="true"]')).not.toBeNull()
    expect(document.querySelectorAll('.settings-subs .skeleton').length).toBeGreaterThan(0)
    expect(subs.queryByText('This node has no subscriptions to show.')).not.toBeInTheDocument()
    expect(subs.queryByRole('meter')).not.toBeInTheDocument()
    expect(subs.queryByText(/\b0\b/)).not.toBeInTheDocument()
  })

  it('says the viewer could not be read, not a bar that never ends, and reads again when asked', async () => {
    const user = userEvent.setup()
    const node = createTestNode({})
    let isFailing = true
    const client = createApiClient(async (request) => (isFailing && isMe(request) ? json({ error: 'The node is down.' }, 503) : node.handle(request)))
    render(
      <TabProviders client={client}>
        <NodeSubscriptions />
      </TabProviders>,
    )
    const subs = within(await section())
    const alert = await subs.findByRole('alert', {}, { timeout: 4000 })
    expect(alert).toHaveTextContent('Could not be read.')
    expect(subs.queryByText('This node has no subscriptions to show.')).not.toBeInTheDocument()
    expect(document.querySelector('.settings-subs .skeleton')).toBeNull()
    isFailing = false
    await user.click(within(alert).getByRole('button', { name: 'Read again' }))
    expect(await subs.findByRole('heading', { level: 3, name: 'Personal plan' }, { timeout: 4000 })).toBeInTheDocument()
  })

  it('says it in Japanese, with 契約 for the list and the reset with the time left', async () => {
    renderApp({ path: '/settings?item=node', locale: 'ja', node: createTestNode({}), enrolled: true })
    const subs = within(await section())
    expect(subs.getByRole('heading', { level: 3, name: '契約' })).toBeInTheDocument()
    expect(subs.getAllByText(/^リセット .+（あと .+）$/).length).toBeGreaterThan(0)
    expect(subs.getAllByText(/^リセットまで約 \d+%$/).length).toBeGreaterThan(0)
    expect(document.body.textContent).not.toContain('資金源')
  })
})
