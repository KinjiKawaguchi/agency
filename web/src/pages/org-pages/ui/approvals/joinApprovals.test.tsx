import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import type { OrgMember } from '@/api/clientApi'
import { POLL_MS } from '@/api/queries'
import { membersOf, WAITING_CLAIM } from '@/mock/features/members'
import { refreshQueries, renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'

type Options = Parameters<typeof createTestNode>[0]
/** What a test makes of one request, or nothing to leave it to the mock node. */
type Stand = (request: Request, path: string) => Response | Promise<Response> | undefined

const json = (body: unknown, status = 200): Response => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })

/** A page of the organization, on a node with the claim routes, and every write it was sent. */
function open(options: Options = {}, stand: Stand = () => undefined, page: 'approvals' | 'members' | 'history' = 'approvals') {
  const node = createTestNode({ members: true, claims: 'waiting', ...options })
  const sent: Array<{ path: string; body: unknown }> = []
  const client = createApiClient(async (request) => {
    const path = new URL(request.url, 'http://mock.local').pathname
    if (request.method === 'POST' && /claim/.test(path)) sent.push({ path, body: await request.clone().json() })
    return stand(request, path) ?? node.handle(request)
  })
  const { history } = renderApp({ path: `/org?page=${page}`, node, client, enrolled: true })
  return { sent, history }
}

const card = async () => within(await screen.findByRole('listitem', { name: 'Dan (finance)' }))
const inviteButton = () => screen.queryByRole('button', { name: 'Invite Dan (finance)' })

describe('who waits for the owner, on a page of their own', () => {
  it('says the seat, the browser and the pairing code', async () => {
    open()
    const waiting = await card()
    expect(waiting.getByText('Firefox on Windows')).toBeInTheDocument()
    expect(waiting.getByText('3f2a-9c01-77be')).toBeInTheDocument()
    expect(screen.getByRole('heading', { level: 2, name: 'Join approvals' })).toBeInTheDocument()
  })

  it('has a row in the menu that counts them, while someone waits', async () => {
    open({}, undefined, 'members')
    expect(await screen.findByRole('link', { name: /^Join approvals.*1 waiting$/ })).toBeInTheDocument()
  })

  it.each([
    ['no one waits', { claims: 'none' }],
    ['the node has no list of them', { claims: undefined }],
  ] as const)('has no row, and its address opens the members, where %s', async (_when, options) => {
    open(options)
    expect(await screen.findByRole('heading', { level: 2, name: 'Members' })).toBeInTheDocument()
    // The rows of the menu come by themselves, before or after the page.
    expect(await screen.findByRole('link', { name: 'Members' })).toHaveAttribute('aria-current', 'page')
    expect(screen.queryByRole('link', { name: /^Join approvals/ })).not.toBeInTheDocument()
  })

  it('offers the seat someone waits for no new link', async () => {
    open({}, undefined, 'members')
    expect(await screen.findByText('Dan (finance)')).toBeInTheDocument()
    await screen.findByRole('link', { name: /^Join approvals/ })
    expect(inviteButton()).not.toBeInTheDocument()
  })

  it('sends the pairing code it showed with an approval, and reads the claims again', async () => {
    const { sent } = open()
    await userEvent.click((await card()).getByRole('button', { name: 'Approve' }))
    await waitFor(() => expect(screen.queryByRole('listitem', { name: 'Dan (finance)' })).not.toBeInTheDocument())
    expect(sent).toEqual([{ path: '/api/claims/acme.dan/confirm', body: { pairingCode: '3f2a-9c01-77be' } }])
  })

  it('draws the claim of a newer link as another card, so that no code changes under the button, and leaves the first where it was', async () => {
    let code = '3f2a-9c01-77be'
    const claim = () => ({ claims: [{ id: 'acme.dan', org: 'acme', seat: 'dan', seatLabel: 'Dan (finance)', deviceLabel: 'Firefox on Windows', pairingCode: code, redeemedAt: '2026-11-20T09:00:00Z' }] })
    open({}, (_request, path) => {
      if (path === '/api/claims') return json(claim())
      if (!path.endsWith('/confirm')) return undefined
      code = '8d14-02c7-5ab9'
      return json({ error: 'not that code' }, 409)
    })
    const first = await screen.findByRole('listitem', { name: 'Dan (finance)' })
    await userEvent.click(within(first).getByRole('button', { name: 'Approve' }))
    expect(await screen.findByText('8d14-02c7-5ab9')).toBeInTheDocument()
    expect(within(first).getByText('3f2a-9c01-77be')).toBeInTheDocument()
    expect(within(first).getByRole('status')).toHaveTextContent('No longer waiting')
    expect(within(first).queryByRole('button', { name: /Approve|Refuse/ })).not.toBeInTheDocument()
    expect(first.nextElementSibling).toHaveTextContent('8d14-02c7-5ab9')
    expect(screen.queryByText('This could not be sent')).not.toBeInTheDocument()
  })

  it('refuses a claim', async () => {
    const { sent } = open()
    await userEvent.click((await card()).getByRole('button', { name: 'Refuse' }))
    await waitFor(() => expect(screen.queryByRole('listitem', { name: 'Dan (finance)' })).not.toBeInTheDocument())
    expect(sent).toEqual([{ path: '/api/claims/acme.dan/reject', body: {} }])
  })

  it('says a confirmation the node holds waits for the root key, in place of the button that sends it', async () => {
    open({ claimsHeld: true })
    await userEvent.click((await card()).getByRole('button', { name: 'Approve' }))
    const waiting = await card()
    expect(await waiting.findByText('Waiting for the root key')).toBeInTheDocument()
    // The mark that explains it is the line's one mark.
    expect(waiting.getByText('Waiting for the root key').closest('.claim-waits')?.querySelectorAll('svg')).toHaveLength(1)
    await userEvent.click(waiting.getByRole('button', { name: 'Waiting for the root key' }))
    expect(await screen.findByText('They join once it is approved on the machine that has the organization’s key.')).toBeVisible()
    expect(waiting.getByText('3f2a-9c01-77be')).toBeVisible()
    expect(waiting.queryByRole('button', { name: 'Approve' })).not.toBeInTheDocument()
    expect(waiting.getByRole('button', { name: 'Refuse' })).toBeInTheDocument()
  })

  const prompted = (screenPrompt: string) => ({ claims: [{ id: 'acme.dan', org: 'acme', seat: 'dan', seatLabel: 'Dan (finance)', deviceLabel: 'Firefox on Windows', pairingCode: '3f2a-9c01-77be', redeemedAt: '2026-11-20T09:00:00Z', screenPrompt }] })

  it('says to check the open prompt and offers no approval', async () => {
    open({}, (_request, path) => (path === '/api/claims' ? json(prompted('up')) : undefined))
    const waiting = await card()
    expect(waiting.getByText('Check the approval prompt')).toBeInTheDocument()
    expect(waiting.queryByText('Waiting for the root key')).not.toBeInTheDocument()
    expect(waiting.queryByRole('button', { name: 'Approve' })).not.toBeInTheDocument()
    expect(waiting.getByRole('button', { name: 'Refuse' })).toBeInTheDocument()
  })

  it('offers the approval of a held claim again where sending it raises the prompt', async () => {
    const { sent } = open({}, (_request, path) => (path === '/api/claims' ? json(prompted('ready')) : undefined))
    const waiting = await card()
    expect(waiting.getByText('Waiting for the root key')).toBeInTheDocument()
    await userEvent.click(waiting.getByRole('button', { name: 'Approve' }))
    await waitFor(() => expect(sent).toEqual([{ path: '/api/claims/acme.dan/confirm', body: { pairingCode: '3f2a-9c01-77be' } }]))
  })

  it('reads the claims again while the prompt is up, and the people once the claim is gone', async () => {
    let claimReads = 0
    let peopleReads = 0
    open({}, (_request, path) => {
      if (path.endsWith('/members')) peopleReads += 1
      if (path !== '/api/claims') return undefined
      claimReads += 1
      return json(claimReads < 2 ? prompted('up') : { claims: [] })
    })
    await card()
    const before = peopleReads
    await waitFor(() => expect(screen.queryByRole('listitem', { name: 'Dan (finance)' })).not.toBeInTheDocument(), { timeout: 4_000 })
    await waitFor(() => expect(peopleReads).toBeGreaterThan(before))
  }, 10_000)

  it.each([
    ['the chart', /^Organization/],
    ['another screen', /^Settings/],
  ])('reads the people again, once, when a claim went while the viewer was on %s and they open the members', async (_where, link) => {
    let isGone = false
    let peopleReads = 0
    open({}, (_request, path) => {
      if (path.endsWith('/members')) peopleReads += 1
      return path === '/api/claims' ? json(isGone ? { claims: [] } : prompted('up')) : undefined
    })
    await card()
    await userEvent.click(screen.getByRole('link', { name: link }))
    await waitFor(() => expect(screen.queryByRole('listitem', { name: 'Dan (finance)' })).not.toBeInTheDocument())
    const before = peopleReads
    isGone = true
    if (link.test('Settings')) await userEvent.click(screen.getByRole('link', { name: /^Organization/ }))
    await userEvent.click(await screen.findByRole('link', { name: 'Members' }))
    await waitFor(() => expect(peopleReads).toBe(before + 1), { timeout: 6_000 })
  }, 20_000)

  it('asks for the claims once a minute on a page that does not show them, for the number in the menu, also while the node has its prompt up', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true })
    try {
      let claimReads = 0
      open({ history: 3 }, (_request, path) => {
        if (path !== '/api/claims') return undefined
        claimReads += 1
        return json(prompted('up'))
      }, 'history')
      await screen.findByRole('link', { name: /^Join approvals.*1 waiting$/ })
      await screen.findByText('#3')
      await act(() => vi.advanceTimersByTimeAsync(10 * POLL_MS))
      expect(claimReads).toBeGreaterThanOrEqual(5)
      expect(claimReads).toBeLessThanOrEqual(6)
    } finally {
      vi.useRealTimers()
    }
  }, 20_000)

  it('offers the approval again once the node, read again, holds it no longer', async () => {
    open({ claimsHeld: true }, (_request, path) => (path.endsWith('/members') ? json(membersOf('acme')) : undefined))
    await userEvent.click((await card()).getByRole('button', { name: 'Approve' }))
    expect(await (await card()).findByRole('button', { name: 'Approve' })).toBeEnabled()
    expect((await card()).queryByText('Waiting for the root key')).not.toBeInTheDocument()
  })

  it('goes on saying the node holds it while the people cannot be read again', async () => {
    let isDown = false
    open({ claimsHeld: true }, (request, path) => {
      if (request.method === 'POST' && path.endsWith('/confirm')) isDown = true
      return isDown && path.endsWith('/members') ? json({ error: 'down' }, 500) : undefined
    })
    await userEvent.click((await card()).getByRole('button', { name: 'Approve' }))
    await waitFor(async () => expect((await card()).getByRole('button', { name: 'Refuse' })).toBeEnabled())
    expect((await card()).getByText('Waiting for the root key')).toBeInTheDocument()
    expect((await card()).queryByRole('button', { name: 'Approve' })).not.toBeInTheDocument()
  })

  const heldFor = (device: string) => ({
    ...membersOf('acme'),
    held: [{ id: 'held-claim', org: 'acme', kind: 'claimSeat', member: 'dan', device, what: 'claim dan', receivedAt: '2026-11-20T09:05:00Z' }],
  })

  it('knows a held confirmation from the node’s list by the seat and the key, and lists it once', async () => {
    open({}, (_request, path) => (path.endsWith('/members') ? json(heldFor('d-3f2a9c0177be')) : undefined))
    const waiting = await card()
    expect(waiting.getByText('Waiting for the root key')).toBeInTheDocument()
    expect(waiting.queryByRole('button', { name: 'Approve' })).not.toBeInTheDocument()
    await userEvent.click(await screen.findByRole('link', { name: 'Members' }))
    expect(await screen.findByRole('list', { name: 'People' })).toBeInTheDocument()
    expect(screen.queryByRole('list', { name: 'Waiting for the root key' })).not.toBeInTheDocument()
  })

  it('does not take a confirmation held for another key of the seat as this one', async () => {
    open({}, (_request, path) => (path.endsWith('/members') ? json(heldFor('d-000000000000')) : undefined))
    const waiting = await card()
    expect(waiting.getByRole('button', { name: 'Approve' })).toBeInTheDocument()
    expect(waiting.queryByText('Waiting for the root key')).not.toBeInTheDocument()
    await userEvent.click(await screen.findByRole('link', { name: 'Members' }))
    expect(await screen.findByRole('list', { name: 'Waiting for the root key' })).toBeInTheDocument()
  })

  it('says an answer the node did not take was not sent', async () => {
    open({}, (_request, path) => (path.endsWith('/confirm') ? json({ error: 'no' }, 403) : undefined))
    await userEvent.click((await card()).getByRole('button', { name: 'Approve' }))
    expect(await (await card()).findByRole('alert')).toHaveTextContent('This could not be sent')
  })

  it('says neither done nor failed when no answer comes, and reads what the node says', async () => {
    let reads = 0
    open({}, (_request, path) => {
      if (path === '/api/claims') reads += 1
      return path.endsWith('/confirm') ? Promise.reject(new TypeError('no answer')) : undefined
    })
    const waiting = await card()
    const before = reads
    await userEvent.click(waiting.getByRole('button', { name: 'Approve' }))
    await waitFor(() => expect(reads).toBeGreaterThan(before))
    await waitFor(async () => expect((await card()).getByRole('button', { name: 'Approve' })).toBeEnabled())
    expect(screen.queryByText('This could not be sent')).not.toBeInTheDocument()
  })

  it('blocks both answers on a replacement claim until the first answer for the seat finishes', async () => {
    let claim = WAITING_CLAIM
    let release: (response: Response) => void = () => undefined
    const { sent } = open({}, (_request, path) => {
      if (path === '/api/claims') return json({ claims: [claim] })
      if (path.endsWith('/confirm')) return new Promise<Response>((resolve) => (release = resolve))
      return undefined
    })
    await userEvent.click((await card()).getByRole('button', { name: 'Approve' }))
    claim = { ...claim, pairingCode: '8d14-02c7-5ab9' }
    await refreshQueries(['claims'])
    const next = within((await screen.findByText(claim.pairingCode)).closest('li') as HTMLElement)
    expect(next.getByRole('button', { name: 'Approve' })).toBeDisabled()
    expect(next.getByRole('button', { name: 'Refuse' })).toBeDisabled()
    expect(next.queryByRole('status')).toBeNull()
    release(json({ error: 'changed' }, 409))
    await waitFor(() => expect(next.getByRole('button', { name: 'Approve' })).toBeEnabled())
    expect(sent).toHaveLength(1)
  })

  it.each([403, 404])('withdraws the code and both answers when a members refresh returns %s', async (status) => {
    let refused = false
    open({}, (_request, path) => (refused && path.endsWith('/members') ? json({ error: 'no' }, status) : undefined))
    expect(await (await card()).findByRole('button', { name: 'Approve' })).toBeEnabled()
    refused = true
    await refreshQueries(['members', 'acme'])
    await waitFor(() => expect(screen.queryByText(WAITING_CLAIM.pairingCode)).toBeNull())
    expect(screen.queryByRole('button', { name: /^(Approve|Refuse)$/ })).toBeNull()
  })

  it('sends one answer for two presses', async () => {
    let release: (response: Response) => void = () => undefined
    const { sent } = open({}, (_request, path) => (path.endsWith('/confirm') ? new Promise<Response>((resolve) => (release = resolve)) : undefined))
    const approve = (await card()).getByRole('button', { name: 'Approve' })
    await userEvent.dblClick(approve)
    expect(approve).toBeDisabled()
    expect(sent).toHaveLength(1)
    release(json({ org: 'acme', seat: 'dan', version: 2 }))
  })

  it('offers no new link while the claims cannot be read, and reads them again when asked', async () => {
    let isDown = true
    open({ claims: 'none' }, (_request, path) => (path === '/api/claims' && isDown ? json({ error: 'down' }, 500) : undefined), 'members')
    expect(await screen.findByText('The people waiting for approval could not be read.')).toBeInTheDocument()
    expect(inviteButton()).not.toBeInTheDocument()
    isDown = false
    await userEvent.click(screen.getByRole('button', { name: 'Load again' }))
    expect(await screen.findByRole('button', { name: 'Invite Dan (finance)' })).toBeInTheDocument()
  })

  it('says nothing of claims, and offers no link, on a node with no list of them', async () => {
    open({ claims: undefined }, undefined, 'members')
    expect(await screen.findByText('Dan (finance)')).toBeInTheDocument()
    expect(inviteButton()).not.toBeInTheDocument()
    expect(screen.queryByText('The people waiting for approval could not be read.')).not.toBeInTheDocument()
  })

  it('offers no link on a node that does not hold the org’s root key', async () => {
    const { canInvite: _canInvite, ...elsewhere } = membersOf('acme') ?? {}
    open({ claims: 'none' }, (_request, path) => (path.endsWith('/members') ? json(elsewhere) : undefined), 'members')
    expect(await screen.findByText('Dan (finance)')).toBeInTheDocument()
    expect(inviteButton()).not.toBeInTheDocument()
  })
})

describe('the cards of the approvals', () => {
  const EVE = { ...WAITING_CLAIM, id: 'acme.eve', seat: 'eve', seatLabel: 'Eve (sales)', pairingCode: '8d14-02c7-5ab9' }
  /** A node where these wait, until they are answered or `leave`. */
  const openWaiting = (waiting: readonly (typeof WAITING_CLAIM)[], joined: readonly OrgMember[] = []) => {
    let claims = waiting
    let hasJoined = false
    const opened = open({}, (request, path) => {
      if (path === '/api/claims') return json({ claims })
      if (path === '/api/orgs/acme/members') return json({ ...membersOf('acme'), members: [...(membersOf('acme')?.members ?? []), ...(hasJoined ? joined : [])] })
      const answered = /^\/api\/claims\/([^/]+)\/(confirm|reject)$/.exec(path)
      if (request.method !== 'POST' || answered === null) return undefined
      const claim = claims.find(({ id }) => id === answered[1])
      claims = claims.filter((one) => one !== claim)
      hasJoined = true
      return answered[2] === 'reject' ? new Response(null, { status: 204 }) : json({ org: 'acme', seat: claim?.seat, version: 2 })
    })
    return { ...opened, setClaims: (now: readonly (typeof WAITING_CLAIM)[]) => (claims = now) }
  }
  const cardNamed = async (name: string) => within(await screen.findByRole('listitem', { name }))
  const order = () => screen.getAllByRole('listitem', { name: /^(Dan|Eve) \(/ }).map((one) => one.getAttribute('aria-label'))

  it('say what they want to join as, ask for the code, and say of which org they become a member', async () => {
    openWaiting([WAITING_CLAIM])
    const waiting = await card()
    expect(waiting.getByText('Wants to join as Dan (finance)')).toBeInTheDocument()
    expect(waiting.getByText('Does their screen show this code?')).toBeInTheDocument()
    expect(waiting.getByText('It shows that this is the person you invited. Refuse if even one character differs.')).toBeInTheDocument()
    expect(waiting.getByText(/^Once approved, this person is a member of Acme /)).toBeInTheDocument()
  })

  it('stay where they are when one is answered: what was pressed is no button any more, and the next one does not take its place', async () => {
    const { sent } = openWaiting([WAITING_CLAIM, EVE])
    const [dan, eve] = [await cardNamed('Dan (finance)'), await cardNamed('Eve (sales)')]
    const pressed = dan.getByRole('button', { name: 'Approve' })
    await userEvent.click(pressed)
    expect(await dan.findByRole('status')).toHaveTextContent('Approved')
    await waitFor(() => expect(pressed).not.toBeInTheDocument())
    expect(dan.queryByRole('button', { name: /Approve|Refuse/ })).not.toBeInTheDocument()
    expect(order()).toEqual(['Dan (finance)', 'Eve (sales)'])
    expect(sent.map(({ path }) => path)).toEqual(['/api/claims/acme.dan/confirm'])
    expect(eve.getByRole('button', { name: 'Approve' })).toBeEnabled()
  })

  it('say that one was refused, and of one that went without an answer from here only that it is gone', async () => {
    const { setClaims } = openWaiting([WAITING_CLAIM, EVE, { ...EVE, id: 'acme.fay', seat: 'fay', seatLabel: 'Fay' }])
    const [dan, eve] = [await cardNamed('Dan (finance)'), await cardNamed('Eve (sales)')]
    await userEvent.click(dan.getByRole('button', { name: 'Refuse' }))
    expect(await dan.findByRole('status')).toHaveTextContent('Refused')
    setClaims([{ ...EVE, id: 'acme.fay', seat: 'fay', seatLabel: 'Fay' }])
    await refreshQueries(['claims'])
    expect(await eve.findByRole('status')).toHaveTextContent('No longer waiting')
    expect(order()).toEqual(['Dan (finance)', 'Eve (sales)'])
  })

  it('turn a ring in the button whose answer is being sent, and in no other', async () => {
    open({}, (_request, path) => (path.endsWith('/reject') ? new Promise<Response>(() => undefined) : undefined))
    const waiting = await card()
    const ringOf = (name: string) => waiting.getByRole('button', { name }).querySelector('[data-slot=spinner]')
    expect(ringOf('Refuse')).toBeNull()
    await userEvent.click(waiting.getByRole('button', { name: 'Refuse' }))
    expect(ringOf('Refuse')).not.toBeNull()
    expect(ringOf('Approve')).toBeNull()
    expect(waiting.getByRole('button', { name: 'Approve' })).toBeDisabled()
  })

  const joiner = (device: string): OrgMember => ({ id: 'dan', label: 'Dan', role: 'member', isHosted: false, devices: [{ id: device, label: 'Firefox on Windows', keyKind: 'ed25519', addedAt: '2026-11-20T09:10:00Z' }] })
  const rowOfDan = async () => (await screen.findByRole('button', { name: /^Dan/ })).closest('li') as HTMLElement

  it('give way to the members after the last answer, at their address, where whoever was let in is lit up', async () => {
    const { history, setClaims } = openWaiting([WAITING_CLAIM], [joiner('d-3f2a9c0177be')])
    await userEvent.click((await card()).getByRole('button', { name: 'Approve' }))
    expect(await screen.findByRole('heading', { level: 2, name: 'Members' })).toBeInTheDocument()
    await waitFor(async () => expect(await rowOfDan()).toHaveClass('mb-new'))
    expect(document.querySelectorAll('.mb-new')).toHaveLength(1)
    expect(history.location.search).toContain('page=members')
    // Somebody else who comes now does not take the page away again.
    setClaims([EVE])
    await refreshQueries(['claims'])
    expect(await screen.findByRole('link', { name: /^Join approvals.*1 waiting$/ })).toBeInTheDocument()
    expect(screen.getByRole('heading', { level: 2, name: 'Members' })).toBeInTheDocument()
  })

  it('light up nobody who came with another key', async () => {
    openWaiting([WAITING_CLAIM], [joiner('d-000000000000')])
    await userEvent.click((await card()).getByRole('button', { name: 'Refuse' }))
    expect(await rowOfDan()).not.toHaveClass('mb-new')
  })

  it('light up nobody on the members’ own page', async () => {
    let hasJoined = false
    open({}, (_request, path) => {
      if (path === '/api/claims') return json({ claims: hasJoined ? [] : [WAITING_CLAIM] })
      return path === '/api/orgs/acme/members' && hasJoined ? json({ ...membersOf('acme'), members: [joiner('d-3f2a9c0177be')] }) : undefined
    }, 'members')
    await screen.findByRole('link', { name: /^Join approvals/ })
    hasJoined = true
    await refreshQueries(['claims'])
    await waitFor(() => expect(screen.queryByRole('link', { name: /^Join approvals/ })).not.toBeInTheDocument())
    expect(await rowOfDan()).not.toHaveClass('mb-new')
  })

  it('are said not to be readable where the address names their page, with the way to read them again', async () => {
    let isDown = true
    open({}, (_request, path) => (path === '/api/claims' && isDown ? json({ error: 'down' }, 500) : undefined))
    expect(await screen.findByRole('heading', { level: 2, name: 'Join approvals' }, { timeout: 5_000 })).toBeInTheDocument()
    expect(screen.queryByRole('listitem', { name: 'Dan (finance)' })).not.toBeInTheDocument()
    const retry = await screen.findByRole('button', { name: 'Load again' })
    isDown = false
    await userEvent.click(retry)
    expect(await screen.findByRole('listitem', { name: 'Dan (finance)' })).toBeInTheDocument()
  }, 15_000)

  it('stay a page while the people of the org cannot be read, which is not that nobody waits', async () => {
    open({}, (_request, path) => (path.endsWith('/members') ? json({ error: 'down' }, 500) : undefined))
    expect(await screen.findByRole('heading', { level: 2, name: 'Join approvals' })).toBeInTheDocument()
    expect(await screen.findByRole('alert')).toBeInTheDocument()
    expect(await screen.findByRole('link', { name: 'Organization, 1 waiting to join' })).toBeInTheDocument()
  })
})

describe('a claim link, made in the seat’s row', () => {
  const ask = async (address: string) => {
    await userEvent.click(await screen.findByRole('button', { name: 'Invite Dan (finance)' }))
    const row = within(screen.getByText('Dan (finance)').closest('li') as HTMLElement)
    expect(await row.findByLabelText('Their email address')).toBeRequired()
    await userEvent.type(row.getByLabelText('Their email address'), address)
    await userEvent.click(row.getByRole('button', { name: 'Invite' }))
    return row
  }

  it('asks for the address, then shows the link and copies it', async () => {
    const written: string[] = []
    const user = userEvent.setup()
    const { sent } = open({ claims: 'none' }, undefined, 'members')
    const row = await ask('dan@example.com')
    expect(await row.findByText('https://acme.example/claim#code=made-up-code')).toBeInTheDocument()
    expect(sent).toEqual([{ path: '/api/orgs/acme/seats/dan/claim-link', body: { email: 'dan@example.com' } }])
    expect(row.getByText(/It is shown only now.*once.*7 days/)).toBeVisible()
    Object.defineProperty(navigator, 'clipboard', { configurable: true, value: { writeText: async (text: string) => void written.push(text) } })
    await user.click(row.getByRole('button', { name: 'Copy the link' }))
    expect(written).toEqual(['https://acme.example/claim#code=made-up-code'])
    // That it was copied is said once it was.
    expect(await row.findByRole('button', { name: 'Copied' })).toBeInTheDocument()
  })

  it('does not keep the link once the form is closed', async () => {
    open({ claims: 'none' }, undefined, 'members')
    const row = await ask('dan@example.com')
    await row.findByText('https://acme.example/claim#code=made-up-code')
    expect(row.getByRole('button', { name: 'Copy the link' })).toHaveFocus()
    await userEvent.click(row.getByRole('button', { name: 'Close' }))
    await userEvent.click(screen.getByRole('button', { name: 'Invite Dan (finance)' }))
    expect(screen.getByLabelText('Their email address')).toHaveValue('')
    expect(screen.queryByText('https://acme.example/claim#code=made-up-code')).not.toBeInTheDocument()
  })

  it('keeps a link just made while the list is narrowed or shows the agents', async () => {
    open({ claims: 'none' }, undefined, 'members')
    const row = await ask('dan@example.com')
    await row.findByText('https://acme.example/claim#code=made-up-code')
    await userEvent.click(screen.getByRole('button', { name: 'Outside' }))
    // Folded away with its row: still there, and nobody reaches it.
    expect(screen.getByText('https://acme.example/claim#code=made-up-code').closest('[inert]')).not.toBeNull()
    await userEvent.click(screen.getByRole('button', { name: 'Agents' }))
    await userEvent.click(screen.getByRole('button', { name: 'People' }))
    await userEvent.click(screen.getByRole('button', { name: 'All' }))
    expect(screen.getByText('https://acme.example/claim#code=made-up-code').closest('[inert]')).toBeNull()
    expect(screen.getByText('https://acme.example/claim#code=made-up-code')).toBeVisible()
  })

  it.each([
    ['claimEmailIsGuest', 'This address already belongs to a guest'],
    ['claimEmailIsOwner', 'This is the address of the node’s administrator'],
    ['invalid', 'This is not an email address'],
    ['conflict', 'The claim link could not be made'],
  ])('words the refusal %s by its code', async (code, words) => {
    open({ claims: 'none' }, (_request, path) => (path.endsWith('/claim-link') ? json({ error: 'no', code }, 400) : undefined), 'members')
    const row = await ask('bob@example.com')
    expect(await row.findByRole('alert')).toHaveTextContent(words)
  })

  it('says nothing of an answer that did not come', async () => {
    open({ claims: 'none' }, (_request, path) => (path.endsWith('/claim-link') ? Promise.reject(new TypeError('no answer')) : undefined), 'members')
    const row = await ask('dan@example.com')
    await waitFor(() => expect(row.getByRole('button', { name: 'Invite' })).toBeEnabled())
    expect(row.queryByRole('alert')).not.toBeInTheDocument()
  })
})
