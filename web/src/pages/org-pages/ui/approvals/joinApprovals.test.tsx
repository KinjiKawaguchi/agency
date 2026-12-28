import { act, fireEvent, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { POLL_MS } from '@/api/queries'
import { membersOf } from '@/mock/features/members'
import { renderApp } from '@/test/render'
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
  renderApp({ path: `/org?page=${page}`, node, client, enrolled: true })
  return { sent }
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
    expect(screen.queryByRole('link', { name: /^Join approvals/ })).not.toBeInTheDocument()
    expect(screen.getByRole('link', { name: 'Members' })).toHaveAttribute('aria-current', 'page')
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

  it('draws the claim of a newer link as another card, so that no code changes under the button', async () => {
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
    expect(first).not.toBeInTheDocument()
    expect(screen.queryByText('This could not be sent.')).not.toBeInTheDocument()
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
    expect(waiting.queryByRole('button', { name: 'Approve' })).not.toBeInTheDocument()
    expect(waiting.getByRole('button', { name: 'Refuse' })).toBeInTheDocument()
  })

  const prompted = (screenPrompt: string) => ({ claims: [{ id: 'acme.dan', org: 'acme', seat: 'dan', seatLabel: 'Dan (finance)', deviceLabel: 'Firefox on Windows', pairingCode: '3f2a-9c01-77be', redeemedAt: '2026-11-20T09:00:00Z', screenPrompt }] })

  it('says to look at the Mac while the node asks there, and offers no approval', async () => {
    open({}, (_request, path) => (path === '/api/claims' ? json(prompted('up')) : undefined))
    const waiting = await card()
    expect(waiting.getByText('Check on the Mac')).toBeInTheDocument()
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
    ['the chart', 'Organization'],
    ['another screen', 'Settings'],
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
    if (link === 'Settings') await userEvent.click(screen.getByRole('link', { name: 'Organization' }))
    await userEvent.click(await screen.findByRole('link', { name: 'Members' }))
    await waitFor(() => expect(peopleReads).toBe(before + 1), { timeout: 6_000 })
  }, 20_000)

  it('asks for the claims once on a page that does not show them, however long it stays open', async () => {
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
      expect(claimReads).toBe(1)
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
    await userEvent.click(screen.getByRole('link', { name: 'Members' }))
    expect(await screen.findByRole('list', { name: 'People' })).toBeInTheDocument()
    expect(screen.queryByRole('heading', { name: 'Waiting for the root key' })).not.toBeInTheDocument()
  })

  it('does not take a confirmation held for another key of the seat as this one', async () => {
    open({}, (_request, path) => (path.endsWith('/members') ? json(heldFor('d-000000000000')) : undefined))
    const waiting = await card()
    expect(waiting.getByRole('button', { name: 'Approve' })).toBeInTheDocument()
    expect(waiting.queryByText('Waiting for the root key')).not.toBeInTheDocument()
    await userEvent.click(screen.getByRole('link', { name: 'Members' }))
    expect(await screen.findByRole('heading', { name: 'Waiting for the root key' })).toBeInTheDocument()
  })

  it('says an answer the node did not take was not sent', async () => {
    open({}, (_request, path) => (path.endsWith('/confirm') ? json({ error: 'no' }, 403) : undefined))
    await userEvent.click((await card()).getByRole('button', { name: 'Approve' }))
    expect(await (await card()).findByRole('alert')).toHaveTextContent('This could not be sent.')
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
    expect(screen.queryByText('This could not be sent.')).not.toBeInTheDocument()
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
    await userEvent.click(screen.getByRole('button', { name: 'Read again' }))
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

describe('a claim link, made on the members screen', () => {
  const ask = async (address: string) => {
    await userEvent.click(await screen.findByRole('button', { name: 'Invite Dan (finance)' }))
    const sheet = within(screen.getByRole('dialog', { name: 'Dan (finance)' }))
    expect(sheet.getByLabelText('Email address')).toBeRequired()
    await userEvent.type(sheet.getByLabelText('Email address'), address)
    await userEvent.click(sheet.getByRole('button', { name: 'Create claim link' }))
    return sheet
  }

  it('asks for the address, then shows the link and copies it', async () => {
    const written: string[] = []
    const user = userEvent.setup()
    const { sent } = open({ claims: 'none' }, undefined, 'members')
    const sheet = await ask('dan@example.com')
    expect(await sheet.findByText('https://acme.example/claim#code=made-up-code')).toBeInTheDocument()
    expect(sent).toEqual([{ path: '/api/orgs/acme/seats/dan/claim-link', body: { email: 'dan@example.com' } }])
    expect(sheet.getByText(/It is shown only now/)).toBeVisible()
    Object.defineProperty(navigator, 'clipboard', { configurable: true, value: { writeText: async (text: string) => void written.push(text) } })
    await user.click(sheet.getByRole('button', { name: 'Copy' }))
    expect(written).toEqual(['https://acme.example/claim#code=made-up-code'])
  })

  it('does not keep the link once the sheet is closed', async () => {
    open({ claims: 'none' }, undefined, 'members')
    const sheet = await ask('dan@example.com')
    await sheet.findByText('https://acme.example/claim#code=made-up-code')
    expect(sheet.getByRole('button', { name: 'Copy' })).toHaveFocus()
    await userEvent.click(sheet.getByRole('button', { name: 'Close' }))
    await userEvent.click(screen.getByRole('button', { name: 'Invite Dan (finance)' }))
    expect(screen.getByLabelText('Email address')).toHaveValue('')
    expect(screen.queryByText('https://acme.example/claim#code=made-up-code')).not.toBeInTheDocument()
  })

  it.each([
    ['Escape', () => userEvent.keyboard('{Escape}')],
    ['a press outside', async () => fireEvent.mouseDown(document.querySelector('.inbox-sheet-wrap') as Element)],
  ])('is let go of at %s, also while it is being made, and the keyboard goes back to the button', async (_way, close) => {
    let release: (response: Response) => void = () => undefined
    const { sent } = open({ claims: 'none' }, (_request, path) => (path.endsWith('/claim-link') ? new Promise<Response>((resolve) => (release = resolve)) : undefined), 'members')
    await ask('dan@example.com')
    await waitFor(() => expect(sent).toHaveLength(1))
    await close()
    expect(screen.queryByRole('dialog', { name: 'Dan (finance)' })).not.toBeInTheDocument()
    expect(inviteButton()).toHaveFocus()
    await act(async () => release(json({ link: 'https://acme.example/claim#code=made-up-code', email: 'dan@example.com', localOnly: false })))
    expect(screen.queryByText('https://acme.example/claim#code=made-up-code')).not.toBeInTheDocument()
  })

  it.each([
    ['claimEmailIsGuest', 'That address already belongs to a guest.'],
    ['claimEmailIsOwner', 'That address is the node owner’s.'],
    ['invalid', 'This is not an email address.'],
    ['conflict', 'The link could not be created.'],
  ])('words the refusal %s by its code', async (code, words) => {
    open({ claims: 'none' }, (_request, path) => (path.endsWith('/claim-link') ? json({ error: 'no', code }, 400) : undefined), 'members')
    const sheet = await ask('bob@example.com')
    expect(await sheet.findByRole('alert')).toHaveTextContent(words)
  })

  it('says nothing of an answer that did not come', async () => {
    open({ claims: 'none' }, (_request, path) => (path.endsWith('/claim-link') ? Promise.reject(new TypeError('no answer')) : undefined), 'members')
    const sheet = await ask('dan@example.com')
    await waitFor(() => expect(sheet.getByRole('button', { name: 'Create claim link' })).toBeEnabled())
    expect(sheet.queryByRole('alert')).not.toBeInTheDocument()
  })
})
