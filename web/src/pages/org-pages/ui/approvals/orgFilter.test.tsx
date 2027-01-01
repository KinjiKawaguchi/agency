import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { membersOf, WAITING_CLAIM } from '@/mock/features/members'
import { refreshQueries, renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'

afterEach(() => window.localStorage.clear())

it('narrows who waits by the orgs chosen, with the members’ own filter and choice, while the menu counts everyone', async () => {
  const inLab = { ...WAITING_CLAIM, id: 'lab.eve', org: 'lab', seat: 'eve', seatLabel: 'Eve (sales)' }
  const node = createTestNode({ members: true, claims: 'waiting', moreOrgs: true })
  const client = createApiClient(async (request) => {
    const path = new URL(request.url, 'http://mock.local').pathname
    if (path === '/api/claims') return Response.json({ claims: [WAITING_CLAIM, inLab] })
    const org = /^\/api\/orgs\/(lab|club)\/members$/.exec(path)?.[1]
    return org === undefined ? node.handle(request) : Response.json({ ...membersOf('acme'), org })
  })
  renderApp({ path: '/org?page=approvals', node, client, enrolled: true })
  const cards = () => screen.queryAllByRole('listitem', { name: /^(Dan|Eve) \(/ }).map((one) => one.getAttribute('aria-label'))
  const chip = (name: string) => within(screen.getByRole('group', { name: 'Organization' })).getByRole('button', { name })
  await waitFor(() => expect(cards()).toEqual(['Dan (finance)', 'Eve (sales)']))

  await userEvent.click(chip('Lab'))
  expect(cards()).toEqual(['Eve (sales)'])
  expect(screen.getByRole('link', { name: /^Join approvals.*2 waiting$/ })).toBeInTheDocument()

  await userEvent.click(screen.getByRole('link', { name: 'Members' }))
  await screen.findByRole('heading', { level: 2, name: 'Members' })
  await waitFor(() => expect(chip('Lab')).toHaveAttribute('aria-pressed', 'true'))
  await userEvent.click(chip('Club'))
  await userEvent.click(chip('Lab'))

  // Only the orgs where somebody waits can be chosen here, and a choice of another org narrows nothing.
  await userEvent.click(screen.getByRole('link', { name: /^Join approvals/ }))
  await screen.findByRole('heading', { level: 2, name: 'Join approvals' })
  expect(within(screen.getByRole('group', { name: 'Organization' })).getAllByRole('button').map((one) => one.textContent)).toEqual(['Acme', 'Lab'])
  await waitFor(() => expect(cards()).toEqual(['Dan (finance)', 'Eve (sales)']))
})

describe('somebody of another org who comes while a code is being compared', () => {
  const inLab = { ...WAITING_CLAIM, id: 'lab.eve', org: 'lab', seat: 'eve', seatLabel: 'Eve (sales)', pairingCode: '8d14-02c7-5ab9' }
  const cards = () => screen.queryAllByRole('listitem', { name: /^(Dan|Eve) \(/ })
  const names = () => cards().map((one) => one.getAttribute('aria-label'))
  /** The page while only Dan of Acme waits; `come` lets Eve of Lab wait too. */
  const openWithDan = async (path: string, people?: (org: string) => Promise<Response>) => {
    let claims = [WAITING_CLAIM]
    const node = createTestNode({ members: true, claims: 'waiting', moreOrgs: true })
    const client = createApiClient(async (request) => {
      const asked = new URL(request.url, 'http://mock.local').pathname
      if (asked === '/api/claims') return Response.json({ claims })
      const org = /^\/api\/orgs\/(acme|lab|club)\/members$/.exec(asked)?.[1]
      return org === undefined ? node.handle(request) : (people?.(org) ?? Response.json({ ...membersOf('acme'), org }))
    })
    const view = renderApp({ path, node, client, enrolled: true })
    await waitFor(() => expect(names()).toEqual(['Dan (finance)']))
    const come = async () => {
      claims = [inLab, WAITING_CLAIM]
      await refreshQueries(['claims'])
      await waitFor(() => expect(names()).toContain('Eve (sales)'))
    }
    return { ...view, come }
  }
  /** Chooses Lab on the page of the members, whose choice this page follows. */
  const chooseLab = async () => {
    const { unmount } = await openWithDan('/org?page=approvals')
    await userEvent.click(await screen.findByRole('link', { name: 'Members' }))
    await userEvent.click(within(await screen.findByRole('group', { name: 'Organization' })).getByRole('button', { name: 'Lab' }))
    unmount()
  }

  it.each([
    ['chosen on the members’ page before', chooseLab, '/org?page=approvals'],
    ['named by the address', () => Promise.resolve(), '/org?page=approvals&org=lab'],
  ])('does not take the place of the card that is there, with their org %s', async (_how, before, path) => {
    await before()
    const { come } = await openWithDan(path)
    const [dan] = cards()
    const above = () => dan?.closest('section')?.previousElementSibling
    const first = above()
    await come()
    expect(names()).toEqual(['Dan (finance)', 'Eve (sales)'])
    expect(cards()[0]).toBe(dan)
    // Nothing comes over the card either: not the filter, which has two orgs to choose from only now.
    expect(above()).toBe(first)
    expect(screen.queryByRole('group', { name: 'Organization' })).not.toBeInTheDocument()
  })

  it('has a card at once, and its answers once their org’s people were read, which moves no other', async () => {
    let answer: () => void = () => undefined
    const read = new Promise<void>((resolve) => (answer = resolve))
    const { come } = await openWithDan('/org?page=approvals', (org) => (org === 'lab' ? read.then(() => Response.json({ ...membersOf('acme'), org })) : Promise.resolve(Response.json(membersOf('acme')))))
    await come()
    const [dan, eve] = cards().map((one) => within(one))
    expect(await dan?.findByRole('button', { name: 'Approve' })).toBeEnabled()
    expect(eve?.getByText('8d14-02c7-5ab9')).toBeInTheDocument()
    expect(eve?.queryByRole('button', { name: /Approve|Refuse/ })).not.toBeInTheDocument()
    answer()
    expect(await eve?.findByRole('button', { name: 'Approve' })).toBeEnabled()
  })
})
