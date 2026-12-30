import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { playPopovers } from '@/test/popovers'
import { currentQueryClient, refreshQueries, renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'

const path = '/org/acme/app?seat=frank'
const read = '/api/orgs/acme/seats/frank/claim-link-status'
const make = '/api/orgs/acme/seats/frank/claim-link'
const until = '2027-03-28T10:00:00Z'
const member = (id: string) => ({ id, label: id.toUpperCase(), isHosted: false, devices: [], role: 'member' })
const seat = { id: 'frank', label: 'Design', askAbout: ['Icons', 'Colors'], answeredBy: ['two', 'one'] }
const members = { org: 'acme', canInvite: true, seats: [seat], members: [member('one'), member('two')], externals: [] }
const status = (state: string) => Response.json({ state, until })
const refused = (status: number) => Response.json({ error: 'private details' }, { status })
const field = () => screen.queryByRole('textbox', { name: 'Their email address' })

interface Options {
  locale?: 'en' | 'ja'
  guest?: boolean
  features?: string[]
  people?: () => Response
  invitation?: () => Response
  claims?: () => Response
  viewer?: () => Response | undefined
  nodeInfo?: () => Response | undefined
}

function open({ locale = 'en', guest = false, features = ['claimLinkMaking', 'claimLinkStatus'], people, invitation, claims, viewer, nodeInfo }: Options = {}) {
  const node = createTestNode({ chart: 'sample', members: true, ...(guest ? { guest: { member: 'one', label: 'ONE' } } : {}) })
  const calls: string[] = []
  const client = createApiClient(async (request) => {
    const url = new URL(request.url, 'http://mock.local')
    calls.push(url.pathname)
    if (url.pathname === '/api/me') return viewer?.() ?? node.handle(request)
    if (url.pathname === '/api/about') {
      const failure = nodeInfo?.()
      if (failure) return failure
      const about = await (await node.handle(request)).json()
      return Response.json({ ...about, capabilities: [...about.capabilities, ...features] })
    }
    if (url.pathname.endsWith('/members')) return people?.() ?? Response.json(members)
    if (url.pathname === '/api/claims') return claims?.() ?? Response.json({ claims: [] })
    if (url.pathname === read) return invitation?.() ?? Response.json({ state: 'none' })
    if (url.pathname === make && request.method === 'POST') {
      return Response.json({ email: '', link: 'https://example.invalid/claim#one-time', localOnly: true })
    }
    return node.handle(request)
  })
  const { history } = renderApp({ path, locale, node, client, enrolled: true, retryDelays: [0] })
  return { history, calls }
}

describe('what the seat is asked and who answers', () => {
  it('keeps the order and marks both as needing approval in the app', async () => {
    playPopovers()
    open({ locale: 'ja' })
    const asks = await screen.findByRole('region', { name: '聞かれること' })
    const relays = screen.getByRole('region', { name: '代理返答者' })
    expect(relays.querySelector('.part-head > .icon use')).toHaveAttribute('href', '#i-stand-in')
    expect(within(asks).getAllByRole('listitem').map((item) => item.textContent)).toEqual(['Icons', 'Colors'])
    expect(within(relays).getAllByRole('listitem').map((item) => item.querySelector('b')?.textContent)).toEqual(['TWO', 'ONE'])
    for (const part of [asks, relays]) {
      await waitFor(() => expect(within(part).getByRole('button', { name: /について$/ })).toHaveAttribute('data-slot', 'info'))
      await userEvent.click(within(part).getByRole('button', { name: /について$/ }))
      expect(within(part).getByText('変更には、アプリでの承認が必要です。')).toBeVisible()
      await userEvent.keyboard('{Escape}')
    }
  })

  it('shows the default answerer and empty topics on a non-root node with members, without reading invitations', async () => {
    const { calls } = open({ people: () => Response.json({ ...members, canInvite: false, seats: [{ ...seat, askAbout: [], answeredBy: [] }] }) })
    expect(await screen.findByText('Not decided yet')).toBeVisible()
    expect(screen.getByText('The team’s owner')).toBeVisible()
    expect(screen.queryByRole('region', { name: 'Invitation' })).toBeNull()
    expect(calls).not.toContain(read)
  })

  it('does not ask for a guest’s members or invitation', async () => {
    const { calls, history } = open({ guest: true })
    await waitFor(() => expect(history.location.pathname).toBe('/desk'))
    expect(calls).not.toContain('/api/orgs/acme/members')
    expect(calls).not.toContain(read)
  })

  it.each([403, 404])('leaves only the chart when members refuses with %i', async (code) => {
    const { calls } = open({ people: () => refused(code) })
    expect(await screen.findByText('No one has joined here yet.')).toBeVisible()
    expect(calls).not.toContain(read)
    expect(field()).toBeNull()
  })
})

describe('the invitation of an open seat', () => {
  it.each([
    ['en', 'Their email address', 'No invitation yet'],
    ['ja', '相手のメールアドレス', 'まだ招待していません'],
  ] as const)('leaves the empty state out beside the form in %s', async (locale, label, empty) => {
    open({ locale })
    expect(await screen.findByRole('textbox', { name: label })).toBeVisible()
    expect(screen.queryByText(empty)).toBeNull()
  })

  it.each([
    ['en', 'No invitation yet'],
    ['ja', 'まだ招待していません'],
  ] as const)('keeps the empty state when only the read is offered in %s', async (locale, empty) => {
    open({ locale, features: ['claimLinkStatus'] })
    expect(await screen.findByText(empty)).toBeVisible()
    expect(screen.queryByRole('form')).toBeNull()
  })

  it('shows the link once only after an explicit write, reads again and forgets the link when the seat changes', async () => {
    const invitation = vi.fn(() => status('waiting')).mockImplementationOnce(() => Response.json({ state: 'none' }))
    const { history, calls } = open({ invitation })
    expect(await screen.findByRole('textbox', { name: 'Their email address' })).toBeVisible()
    expect(calls).not.toContain(make)
    // The menu reads all claims for its count. The seat asks only for its own status.
    expect(calls.filter((url) => url === '/api/claims').length).toBeLessThanOrEqual(1)
    await userEvent.type(field()!, ['seat', 'example.invalid'].join('@'))
    await userEvent.click(screen.getByRole('button', { name: 'Invite' }))
    expect(await screen.findByText(/#one-time/)).toBeVisible()
    expect(await screen.findByText('Waiting for them to open the link')).toBeVisible()
    expect(screen.getByText(/opens only on the machine/)).toBeVisible()
    expect(calls.filter((url) => url === make)).toHaveLength(1)
    expect(JSON.stringify(currentQueryClient().getQueryCache().getAll().map((query) => query.state.data))).not.toContain('#one-time')
    history.push('/org/acme?seat=grace')
    await waitFor(() => expect(screen.queryByText(/#one-time/)).toBeNull())
    history.push(path)
    expect(await screen.findByText('Waiting for them to open the link')).toBeVisible()
    expect(screen.queryByText(/#one-time/)).toBeNull()
    expect(field()).toHaveValue('')
  })

  it('keeps a newly made link available when the members read needs a retry', async () => {
    const people = vi.fn(() => Response.json(members))
    open({ people })
    await userEvent.type(await screen.findByRole('textbox', { name: 'Their email address' }), ['seat', 'example.invalid'].join('@'))
    await userEvent.click(screen.getByRole('button', { name: 'Invite' }))
    expect(await screen.findByText(/#one-time/)).toBeVisible()
    people.mockImplementation(() => refused(503))
    await refreshQueries(['members'])
    expect(await screen.findByRole('button', { name: 'Load again' })).toBeVisible()
    expect(screen.getByText(/#one-time/)).toBeVisible()
    people.mockImplementation(() => refused(403))
    await refreshQueries(['members'])
    await waitFor(() => expect(screen.queryByText(/#one-time/)).toBeNull())
  })

  it.each(['me', 'about'] as const)('keeps the newly made link when the browser retries %s', async (query) => {
    const answer = vi.fn<() => Response | undefined>(() => undefined)
    open(query === 'me' ? { viewer: answer } : { nodeInfo: answer })
    await userEvent.type(await screen.findByRole('textbox', { name: 'Their email address' }), ['seat', 'example.invalid'].join('@'))
    await userEvent.click(screen.getByRole('button', { name: 'Invite' }))
    expect(await screen.findByText(/#one-time/)).toBeVisible()
    answer.mockReturnValue(refused(503))
    await refreshQueries([query])
    expect(await screen.findByRole('button', { name: 'Load again' })).toBeVisible()
    expect(screen.getByText(/#one-time/)).toBeVisible()
  })

  it.each(['waiting', 'used', 'ended'])('shows the deadline of a %s invitation, protecting a claim in progress', async (state) => {
    open({ invitation: () => status(state) })
    const part = await screen.findByRole('region', { name: 'Invitation' })
    expect((await within(part).findByRole('status')).querySelector('time')).toHaveAttribute('datetime', until)
    expect(field() !== null).toBe(state !== 'used')
  })

  it('reads status independently of the offer to make a link, even for a record with no readable time', async () => {
    open({ features: ['claimLinkStatus'], invitation: () => Response.json({ state: 'ended' }) })
    expect(await screen.findByText('Invitation ended')).toBeVisible()
    expect(field()).toBeNull()
  })

  it('withdraws a form already being filled when the link is used', async () => {
    const invitation = vi.fn(() => status('waiting'))
    const { calls } = open({ invitation })
    await userEvent.type(await screen.findByRole('textbox', { name: 'Their email address' }), 'draft')
    invitation.mockImplementation(() => status('used'))
    await refreshQueries(['invitation'])
    expect(await screen.findByText('Link opened, awaiting approval')).toBeVisible()
    expect(field()).toBeNull()
    expect(calls).not.toContain(make)
    invitation.mockImplementation(() => status('ended'))
    await refreshQueries(['invitation'])
    expect(await screen.findByText('Invitation ended')).toBeVisible()
    expect(field()).toHaveValue('')
  })

  it.each([404, 500, 503])('drops a stale answer after %i and waits for a successful retry to offer a link', async (code) => {
    const invitation = vi.fn(() => status('waiting'))
    open({ invitation })
    expect(await screen.findByText('Waiting for them to open the link')).toBeVisible()
    await userEvent.type(field()!, 'draft')
    invitation.mockImplementationOnce(() => refused(code))
    await refreshQueries(['invitation'])
    expect(await screen.findByText('The invitation could not be read.')).toBeVisible()
    expect(screen.queryByText('No invitation yet')).toBeNull()
    expect(screen.queryByText('private details')).toBeNull()
    expect(field()).toBeNull()
    await userEvent.click(screen.getByRole('button', { name: 'Load again' }))
    expect(await screen.findByText('Waiting for them to open the link')).toBeVisible()
    expect(field()).toBeVisible()
  })

  it('does not read status on an older node or replace a claim it lists', async () => {
    const claim = { id: 'acme.frank', seat: 'frank', org: 'acme', seatLabel: 'Design', deviceLabel: 'Screen', pairingCode: 'test', redeemedAt: until }
    const { calls } = open({ features: ['claimLinkMaking'], claims: () => Response.json({ claims: [claim] }) })
    expect(await screen.findByText('Link opened, awaiting approval')).toBeVisible()
    expect(field()).toBeNull()
    expect(calls).not.toContain(read)
  })

  it('offers a link after the older node reports nobody waiting, without inferring a state', async () => {
    const { calls } = open({ features: ['claimLinkMaking'] })
    expect(await screen.findByRole('textbox', { name: 'Their email address' })).toBeVisible()
    expect(calls).not.toContain(read)
    expect(screen.queryByText('No invitation yet')).toBeNull()
  })
})
