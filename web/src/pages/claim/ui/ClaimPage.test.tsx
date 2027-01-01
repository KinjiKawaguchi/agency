import { act, screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { SignInExpiredError } from '@/api/session'
import { fromBase64 } from '@/shared/public-key'
import { deviceKeyOf } from '@/entities/device-key'
import { createMockNode } from '@/mock/node'
import { memoryKeyStore, renderApp } from '@/test/render'
import { forgetClaimCode } from '../model/claimCode'
import { CLAIM_POLL_MS } from '../model/useClaim'

const CODE = 'k3JfA9xQ2mVb7LzP'
const SEAT = { code: CODE, seat: 'Carol (finance)', org: 'Acme' }

/** The page a person lands on after signing in, with the code the landing page left in this tab. */
function land(claim: Parameters<typeof createMockNode>[0] = { claim: SEAT }, options: { locale?: 'en' | 'ja'; hasCode?: boolean } = {}) {
  if (options.hasCode !== false) window.sessionStorage.setItem('agency.claimCode', CODE)
  const node = createMockNode(claim)
  const requests: Array<{ method: string; url: string; body: string }> = []
  const client = createApiClient(async (request) => {
    requests.push({ method: request.method, url: request.url, body: await request.clone().text() })
    return node.handle(request)
  })
  const keyStore = memoryKeyStore()
  lastKeyStore = keyStore
  const view = renderApp({ path: '/claim/continue', node, client, enrolled: false, keyStore, ...(options.locale === undefined ? {} : { locale: options.locale }) })
  return { node, requests, keyStore, view }
}

let lastKeyStore: ReturnType<typeof memoryKeyStore> | undefined

/** The pairing code as the page draws it, in its groups of four, back in the form the key and the node give it. */
const shownCode = (element: HTMLElement): string => Array.from(element.querySelectorAll('span'), (group) => (group.textContent ?? '').trim()).join('-')

/** What no step of the page draws: the frame of a card, the bar and menu of the app, and the old seal beside the name. */
function expectFlat(): void {
  expect(document.querySelector('main.claim')).not.toBeNull()
  expect(document.querySelector('.page, .brand-seal, .shell-body, [data-slot="sidebar"]')).toBeNull()
  expect(screen.queryByRole('navigation')).not.toBeInTheDocument()
  expect(screen.getAllByRole('heading')).toHaveLength(1)
}

/** The key pair the last page made, once it has. */
async function keyStoreOf(): Promise<{ held: CryptoKeyPair }> {
  const held = await lastKeyStore?.load()
  if (held === undefined) throw new Error('No key was made.')
  return { held }
}

describe('claiming a seat by link', () => {
  beforeEach(() => {
    forgetClaimCode()
    window.history.replaceState(null, '', '/')
  })

  it('takes the seat with this browser’s key, shows the pairing code large for the owner to compare, and has no bar of the app', async () => {
    const { node, keyStore } = land()
    expect(await screen.findByRole('heading', { level: 1, name: 'Tell this code to the person who invited you' })).toBeInTheDocument()
    expect(screen.getByText(/You are taking “/)).toHaveTextContent('You are taking “Carol (finance)” in Acme')
    expect(screen.getByText('Carol (finance)').tagName).toBe('B')
    expect(screen.getByText('Acme').tagName).toBe('B')
    const code = screen.getByLabelText('Pairing code of this browser')
    // Spaces between the groups, none around them: it is read out and copied as the owner says it.
    expect(code.textContent).toMatch(/^[0-9a-f]{4} [0-9a-f]{4} [0-9a-f]{4}$/)
    expect(code.querySelectorAll('span')).toHaveLength(3)
    expect(screen.getByText('This page moves on by itself once they confirm')).toBeInTheDocument()
    expect(screen.getByText(/differs in any character, stop/)).toBeInTheDocument()
    // The step waits for the owner and has no button: the page goes on by itself.
    expect(screen.queryByRole('button')).not.toBeInTheDocument()
    expect(screen.queryByRole('link')).not.toBeInTheDocument()
    expectFlat()
    // The code is the one of the key this browser made and sent.
    const held = await keyStore.load()
    expect(held).toBeDefined()
    expect(shownCode(code)).toBe((await deviceKeyOf(held as CryptoKeyPair)).pairingCode)
    expect(node.claim.state()?.pairingCode).toBe(shownCode(code))
    // The link is spent: its code is out of this tab, so a reload does not try it again.
    expect(window.sessionStorage.getItem('agency.claimCode')).toBeNull()
  })

  it('goes on by itself once the owner confirms, and says the person is in, with the way to what waits for them', async () => {
    vi.useFakeTimers({ toFake: ['setInterval', 'clearInterval'] })
    try {
      const { node } = land()
      await screen.findByLabelText('Pairing code of this browser')
      node.claim.confirm()
      await act(async () => {
        await vi.advanceTimersByTimeAsync(CLAIM_POLL_MS)
      })
      expect(await screen.findByRole('heading', { level: 1, name: 'You’re in' })).toBeInTheDocument()
      expect(screen.getByText(/You now take/)).toHaveTextContent('You now take “Carol (finance)” in Acme. Your decisions are signed with the key of this browser.')
      expect(screen.getByText('Acme').tagName).toBe('B')
      // One round button, with the inbox icon, to the inbox.
      const toInbox = screen.getByRole('link', { name: 'Open Decisions' })
      expect(toInbox).toHaveAttribute('href', '/desk')
      expect(toInbox).toHaveClass('h-11', 'bg-primary')
      expect(toInbox.querySelector('use')).toHaveAttribute('href', '#i-inbox')
      expect(document.querySelector('.claim-mark use')).toHaveAttribute('href', '#i-check')
      expect(screen.getAllByRole('link')).toHaveLength(1)
      expect(screen.queryByLabelText('Pairing code of this browser')).not.toBeInTheDocument()
      expectFlat()
    } finally {
      vi.useRealTimers()
    }
  })

  it('does not ask whether the owner has confirmed while the tab is hidden', async () => {
    vi.useFakeTimers({ toFake: ['setInterval', 'clearInterval'] })
    Object.defineProperty(document, 'visibilityState', { value: 'hidden', configurable: true })
    try {
      const { node, requests } = land()
      await screen.findByLabelText('Pairing code of this browser')
      const before = requests.length
      node.claim.confirm()
      await act(async () => {
        await vi.advanceTimersByTimeAsync(CLAIM_POLL_MS * 3)
      })
      expect(requests.length).toBe(before)
      expect(screen.queryByRole('heading', { name: 'You’re in' })).not.toBeInTheDocument()
    } finally {
      Object.defineProperty(document, 'visibilityState', { value: 'visible', configurable: true })
      vi.useRealTimers()
    }
  })

  it('shows where the claim stands when the page is read again with no code: the person has no link to hold any more', async () => {
    const first = land()
    await screen.findByLabelText('Pairing code of this browser')
    first.view.unmount()
    forgetClaimCode()
    // The same key, as the browser keeps it (another store object over it, as a reload makes one).
    renderApp({ path: '/claim/continue', node: first.node, enrolled: false, keyStore: { load: first.keyStore.load, save: first.keyStore.save } })
    expect(await screen.findByLabelText('Pairing code of this browser')).toBeInTheDocument()
  })

  it('says it needs the link when there is no code and no claim to ask about', async () => {
    land({ claim: SEAT }, { hasCode: false })
    expect(await screen.findByText('This page needs the link you were sent. Open that link again.')).toHaveClass('claim-problem')
    expect(screen.queryByText(/Making the key of this browser/)).not.toBeInTheDocument()
    expectFlat()
  })

  it.each([
    [{ ...SEAT, code: 'someOtherCode12345' }, /not valid, or it was already used/],
    [{ ...SEAT, failWith: 'unknown' as const }, /not valid, or it was already used/],
    [{ ...SEAT, failWith: 'expired' as const }, /This link has expired/],
    [{ ...SEAT, failWith: 'taken' as const }, /already taken/],
  ])('says why the link cannot be used (%#), and what to do', async (claim, sentence) => {
    land({ claim })
    expect(await screen.findByRole('alert')).toHaveTextContent(sentence)
    expect(screen.getByRole('alert')).toHaveClass('claim-problem')
    expect(screen.queryByLabelText('Pairing code of this browser')).not.toBeInTheDocument()
    // A link that is spent has nothing to try again: no button.
    expect(screen.queryByRole('button')).not.toBeInTheDocument()
    expect(screen.queryByRole('link')).not.toBeInTheDocument()
    expectFlat()
    // The code is spent: it is gone from the tab, so a reload does not try it again.
    expect(window.sessionStorage.getItem('agency.claimCode')).toBeNull()
  })

  it('says the link was made for another address, offers to sign out, keeps the code for another try, and goes on once the right address is in', async () => {
    const { node } = land({ claim: { ...SEAT, failWith: 'other-email' } })
    expect(await screen.findByRole('alert')).toHaveTextContent('made for another address')
    // A node that does not list `signOut` cannot say, so the path of Access is drawn, as before.
    expect(await screen.findByRole('link', { name: 'Sign out' })).toHaveAttribute('href', '/cdn-cgi/access/logout')
    expect(window.sessionStorage.getItem('agency.claimCode')).toBe(CODE)
    expect(node.claim.state()).toBeUndefined()
    // The one button that fits is to sign out: signing in again is a new visit, which claims again with the code kept.
    expect(screen.queryByRole('button')).not.toBeInTheDocument()
    expectFlat()
  })

  describe('the sign-out the node names', () => {
    const OTHER_EMAIL = { ...SEAT, failWith: 'other-email' } as const
    const aboutReads = (requests: Array<{ method: string; url: string }>) => requests.filter((one) => one.url.endsWith('/api/about'))

    it.each([
      ['a path of the host', '/cdn-cgi/access/logout'],
      ['an https address of a gateway', 'https://login.example.com/logout?next=%2Fclaim'],
    ])('draws the sign-out where the node says it is: %s', async (_name, place) => {
      land({ claim: OTHER_EMAIL, signOut: place })
      expect(await screen.findByRole('link', { name: 'Sign out' })).toHaveAttribute('href', place)
      expect(screen.getByRole('alert')).toHaveTextContent('Sign out, then sign in with the address it was sent to.')
    })

    it('draws no sign-out when the node lists the capability and has none, and still offers to try again', async () => {
      const { requests } = land({ claim: OTHER_EMAIL, signOut: false })
      expect(await screen.findByRole('alert')).toHaveTextContent('made for another address')
      await waitFor(() => expect(aboutReads(requests)).toHaveLength(1))
      await act(async () => {})
      expect(screen.queryByText('Sign out')).not.toBeInTheDocument()
      expect(screen.getByRole('button', { name: 'Try again' })).toBeInTheDocument()
      // The sentence does not tell the person to use a control that is not there.
      expect(screen.getByRole('alert')).toHaveTextContent('This link was made for another address. Sign in with the address it was sent to.')
      expect(screen.getByRole('alert')).not.toHaveTextContent('Sign out')
    })

    it.each(['javascript:alert(1)', '//elsewhere.example/logout', 'http://login.example.com/logout', 'logout', '/\\elsewhere.example'])('draws no sign-out for an address it will not follow: %s', async (place) => {
      const { requests } = land({ claim: OTHER_EMAIL, signOut: place })
      expect(await screen.findByRole('alert')).toHaveTextContent('made for another address')
      await waitFor(() => expect(aboutReads(requests)).toHaveLength(1))
      await act(async () => {})
      expect(screen.queryByText('Sign out')).not.toBeInTheDocument()
      expect(screen.getByRole('alert')).not.toHaveTextContent('Sign out')
    })

    it('draws nothing in its place while the node has not said, then the path of Access when the node refuses to say (the person a claim is refused to may not read about either)', async () => {
      const node = createMockNode({ claim: OTHER_EMAIL, signOut: 'https://login.example.com/logout' })
      window.sessionStorage.setItem('agency.claimCode', CODE)
      let release: (() => void) | undefined
      const held = new Promise<void>((resolve) => (release = resolve))
      const client = createApiClient(async (request) => {
        if (new URL(request.url, 'http://mock.local').pathname === '/api/about') {
          await held
          return new Response(JSON.stringify({ error: 'Not for this person.' }), { status: 403, headers: { 'content-type': 'application/json' } })
        }
        return node.handle(request)
      })
      renderApp({ path: '/claim/continue', node, client, enrolled: false, keyStore: memoryKeyStore() })
      expect(await screen.findByRole('alert')).toHaveTextContent('made for another address')
      expect(screen.queryByText('Sign out')).not.toBeInTheDocument()
      release?.()
      // It cannot say, so the way out the page had stays, and the sentence offers it.
      expect(await screen.findByRole('link', { name: 'Sign out' })).toHaveAttribute('href', '/cdn-cgi/access/logout')
      expect(screen.getByRole('alert')).toHaveTextContent('Sign out, then sign in with the address it was sent to.')
      expect(screen.queryByRole('button')).not.toBeInTheDocument()
    })

    it('does not read what the node says about itself when the page has no sign-out to draw', async () => {
      const { requests } = land({ claim: { ...SEAT, failWith: 'expired' }, signOut: '/cdn-cgi/access/logout' })
      expect(await screen.findByRole('alert')).toHaveTextContent('expired')
      await act(async () => {})
      expect(aboutReads(requests)).toHaveLength(0)
    })
  })

  // The refusal of a claim names where to sign out (`ClaimRefused.signOut`): the node's own word, which wins over `about` and makes the page ask nothing of it. One without the
  // field is the node's `about` to tell (the tests above).
  describe('the sign-out the refusal names', () => {
    const refusedWith = (place: unknown) => {
      const node = createMockNode({ claim: { ...SEAT, failWith: 'other-email' }, signOut: 'https://about.example.com/logout' })
      window.sessionStorage.setItem('agency.claimCode', CODE)
      const requests: Array<{ method: string; url: string }> = []
      const client = createApiClient(async (request) => {
        requests.push({ method: request.method, url: request.url })
        const response = await node.handle(request)
        if (request.method !== 'POST' || response.status !== 403) return response
        const refusal = (await response.json()) as Record<string, unknown>
        return new Response(JSON.stringify({ ...refusal, signOut: place }), { status: 403, headers: { 'content-type': 'application/json' } })
      })
      renderApp({ path: '/claim/continue', node, client, enrolled: false, keyStore: memoryKeyStore() })
      return requests
    }
    const aboutReads = (requests: Array<{ url: string }>) => requests.filter((one) => one.url.endsWith('/api/about'))

    it.each([
      ['a path of the host (Access)', '/cdn-cgi/access/logout'],
      ['an https address of a gateway (OIDC)', 'https://login.example.com/logout?next=%2Fclaim'],
    ])('draws the sign-out where the refusal says it is, and not where about says, and asks nothing of about: %s', async (_name, place) => {
      const requests = refusedWith(place)
      expect(await screen.findByRole('link', { name: 'Sign out' })).toHaveAttribute('href', place)
      expect(screen.getByRole('alert')).toHaveTextContent('Sign out, then sign in with the address it was sent to.')
      await act(async () => {})
      expect(aboutReads(requests)).toHaveLength(0)
    })

    it.each(['javascript:alert(1)', '//elsewhere.example/logout', 'http://login.example.com/logout', 'logout', ''])('draws no sign-out for a place it will not follow, and does not ask about in its stead: %j', async (place) => {
      const requests = refusedWith(place)
      expect(await screen.findByRole('alert')).toHaveTextContent('This link was made for another address. Sign in with the address it was sent to.')
      await act(async () => {})
      expect(screen.queryByText('Sign out')).not.toBeInTheDocument()
      expect(screen.getByRole('button', { name: 'Try again' })).toBeInTheDocument()
      expect(aboutReads(requests)).toHaveLength(0)
    })

    it.each([5, null, ['/logout']])('takes a place that is not text for no place, and about tells: %j', async (place) => {
      refusedWith(place)
      expect(await screen.findByRole('link', { name: 'Sign out' })).toHaveAttribute('href', 'https://about.example.com/logout')
    })
  })

  it('says the node cannot be reached, keeps the code, and claims when it is tried again', async () => {
    const user = userEvent.setup()
    const node = createMockNode({ claim: SEAT })
    window.sessionStorage.setItem('agency.claimCode', CODE)
    let isUp = false
    const client = createApiClient((request) => (isUp ? node.handle(request) : Promise.reject(new TypeError('Failed to fetch'))))
    renderApp({ path: '/claim/continue', node, client, enrolled: false, keyStore: memoryKeyStore() })
    expect(await screen.findByRole('alert')).toHaveTextContent('The node cannot be reached')
    expect(window.sessionStorage.getItem('agency.claimCode')).toBe(CODE)
    expect(screen.getAllByRole('button')).toHaveLength(1)
    expectFlat()
    isUp = true
    await user.click(screen.getByRole('button', { name: 'Try again' }))
    expect(await screen.findByLabelText('Pairing code of this browser')).toBeInTheDocument()
  })

  it('says the sign-in ended, with the one button that reloads', async () => {
    const node = createMockNode({ claim: SEAT })
    window.sessionStorage.setItem('agency.claimCode', CODE)
    const client = createApiClient(() => Promise.reject(new SignInExpiredError()))
    renderApp({ path: '/claim/continue', node, client, enrolled: false, keyStore: memoryKeyStore() })
    expect(await screen.findByRole('alert')).toHaveTextContent('Your sign-in ended. Reload to sign in again.')
    expect(screen.getAllByRole('button')).toHaveLength(1)
    expect(screen.getByRole('button', { name: 'Reload' })).toHaveClass('h-11', 'bg-primary')
    expect(window.sessionStorage.getItem('agency.claimCode')).toBe(CODE)
    expectFlat()
    // The button reloads the page, which signs in again and claims again with the code kept.
    const original = window.location
    const reload = vi.fn()
    Object.defineProperty(window, 'location', { configurable: true, value: { ...original, reload } })
    try {
      await userEvent.setup().click(screen.getByRole('button', { name: 'Reload' }))
      expect(reload).toHaveBeenCalledTimes(1)
    } finally {
      Object.defineProperty(window, 'location', { configurable: true, value: original })
    }
  })

  it('says the seat could not be taken, and what happened in the app’s words, when the refusal is none of the known ones', async () => {
    const node = createMockNode({ claim: SEAT })
    window.sessionStorage.setItem('agency.claimCode', CODE)
    const client = createApiClient(async () => new Response(JSON.stringify({ error: 'the store is full' }), { status: 422 }))
    renderApp({ path: '/claim/continue', node, client, enrolled: false, keyStore: memoryKeyStore() })
    expect(await screen.findByRole('alert')).toHaveTextContent('The seat could not be taken. The node did not accept it.')
    expect(screen.queryByText(/the store is full/)).not.toBeInTheDocument()
    expect(screen.queryByRole('button')).not.toBeInTheDocument()
    expectFlat()
  })

  it('draws the page flat while the seat is being taken, before there is anything to say', async () => {
    const node = createMockNode({ claim: SEAT })
    window.sessionStorage.setItem('agency.claimCode', CODE)
    const client = createApiClient(() => new Promise<Response>(() => {}))
    renderApp({ path: '/claim/continue', node, client, enrolled: false, keyStore: memoryKeyStore() })
    expect(await screen.findByText('Making the key of this browser and taking the seat…')).toBeInTheDocument()
    expect(screen.queryByText(/needs the link you were sent|cannot make the key/)).not.toBeInTheDocument()
    expectFlat()
  })

  it('says this browser cannot make the key, and claims nothing', async () => {
    const spy = vi.spyOn(crypto.subtle, 'generateKey').mockRejectedValue(new Error('not supported'))
    try {
      const { node } = land()
      expect(await screen.findByRole('alert')).toHaveTextContent('cannot make the key your decisions are signed with')
      expect(node.claim.state()).toBeUndefined()
      expect(screen.queryByText(/needs the link you were sent/)).not.toBeInTheDocument()
      expectFlat()
    } finally {
      spy.mockRestore()
    }
  })

  it('signs the code with the key it sends, so that the node sees this browser holds it', async () => {
    const { requests } = land()
    await screen.findByLabelText('Pairing code of this browser')
    const sent = JSON.parse(requests.find((one) => one.method === 'POST')?.body ?? '') as { code: string; publicKey: string; signature: string }
    const key = await crypto.subtle.importKey('raw', fromBase64(sent.publicKey), 'Ed25519', true, ['verify'])
    const text = new TextEncoder().encode(`agency/v1/claim-redeem\n${CODE}`)
    expect(await crypto.subtle.verify('Ed25519', key, fromBase64(sent.signature), text)).toBe(true)
  })

  it('claims nothing when the key cannot sign', async () => {
    const spy = vi.spyOn(crypto.subtle, 'sign').mockRejectedValue(new Error('not supported'))
    try {
      const { node, requests } = land()
      expect(await screen.findByRole('alert')).toHaveTextContent('The key of this browser could not be made: not supported')
      expect(node.claim.state()).toBeUndefined()
      expect(requests.filter((one) => one.method === 'POST')).toEqual([])
    } finally {
      spy.mockRestore()
    }
  })

  it('sends the code to the node once, in the body of the claim, and puts it in no address, no storage, and no other call', async () => {
    window.history.replaceState(null, '', `/claim/continue#code=${CODE}`)
    const { requests } = land({ claim: SEAT }, { hasCode: false })
    await screen.findByLabelText('Pairing code of this browser')
    expect(window.location.hash).toBe('')
    expect(requests.filter((one) => one.url.includes(CODE))).toEqual([])
    expect(requests.filter((one) => one.body.includes(CODE)).map((one) => `${one.method} ${new URL(one.url).pathname}`)).toEqual(['POST /api/claim'])
    expect(JSON.stringify({ ...window.localStorage })).not.toContain(CODE)
    expect(JSON.stringify({ ...window.sessionStorage })).not.toContain(CODE)
    expect(document.body.textContent).not.toContain(CODE)
  })

  it('refuses a second claim with the same link: it works once', async () => {
    const first = land()
    await screen.findByLabelText('Pairing code of this browser')
    first.view.unmount()
    window.sessionStorage.setItem('agency.claimCode', CODE)
    forgetClaimCode()
    window.sessionStorage.setItem('agency.claimCode', CODE)
    renderApp({ path: '/claim/continue', node: first.node, enrolled: false, keyStore: memoryKeyStore() })
    expect(await screen.findByRole('alert')).toHaveTextContent(/not valid, or it was already used/)
  })

  it('works the pairing code out from this browser’s own key, and shows it, whatever the node answers', async () => {
    land()
    const code = await screen.findByLabelText('Pairing code of this browser')
    const held = await (await import('@/entities/device-key')).deviceKeyOf((await keyStoreOf()).held)
    expect(shownCode(code)).toBe(held.pairingCode)
  })

  it('refuses, and shows no code, when the node answers another code than the one of the key this browser made: the owner’s comparison would bind nothing', async () => {
    const { node } = land({ claim: { ...SEAT, answersCode: 'aaaa-bbbb-cccc' } })
    expect(await screen.findByRole('alert')).toHaveTextContent('The node holds another key than the one this browser made')
    expect(screen.queryByLabelText('Pairing code of this browser')).not.toBeInTheDocument()
    expect(document.body.textContent).not.toContain('aaaa-bbbb-cccc')
    expect(screen.queryByRole('button', { name: 'Try again' })).not.toBeInTheDocument()
    expect(window.sessionStorage.getItem('agency.claimCode')).toBeNull()
    expect(node.claim.state()?.state).toBe('waiting')
  })

  it('refuses, and takes the code off the screen, when the node comes to hold another key while the page waits', async () => {
    vi.useFakeTimers({ toFake: ['setInterval', 'clearInterval'] })
    try {
      const { node } = land()
      await screen.findByLabelText('Pairing code of this browser')
      node.claim.holdOtherKey('dddd-eeee-ffff')
      await act(async () => {
        await vi.advanceTimersByTimeAsync(CLAIM_POLL_MS)
      })
      expect(await screen.findByRole('alert')).toHaveTextContent('The node holds another key')
      expect(screen.queryByLabelText('Pairing code of this browser')).not.toBeInTheDocument()
    } finally {
      vi.useRealTimers()
    }
  })

  it('refuses when the page is read again in a browser that no longer has the key it claimed with', async () => {
    const first = land()
    await screen.findByLabelText('Pairing code of this browser')
    first.view.unmount()
    forgetClaimCode()
    // Another store: another key, as after the site data was cleared. The node's answer is about the first.
    renderApp({ path: '/claim/continue', node: first.node, enrolled: false, keyStore: memoryKeyStore() })
    expect(await screen.findByRole('alert')).toHaveTextContent('The node holds another key')
    expect(screen.queryByLabelText('Pairing code of this browser')).not.toBeInTheDocument()
  })

  it('makes the key this browser claims with non-extractable: nothing, not even this page, can read it out', async () => {
    const { keyStore } = land()
    await screen.findByLabelText('Pairing code of this browser')
    const held = (await keyStore.load()) as CryptoKeyPair
    expect(held.privateKey.extractable).toBe(false)
    await expect(crypto.subtle.exportKey('pkcs8', held.privateKey)).rejects.toThrow()
  })

  it('claims once, though the page is drawn again while the claim is on its way', async () => {
    const node = createMockNode({ claim: SEAT })
    window.sessionStorage.setItem('agency.claimCode', CODE)
    const claims: string[] = []
    const client = createApiClient(async (request) => {
      if (request.method === 'POST' && new URL(request.url).pathname === '/api/claim') {
        claims.push(request.url)
        // Slow enough that the page is drawn again (the key's state, the language) before the answer comes.
        await new Promise((resolve) => setTimeout(resolve, 150))
      }
      return node.handle(request)
    })
    renderApp({ path: '/claim/continue', node, client, enrolled: false, keyStore: memoryKeyStore() })
    expect(await screen.findByLabelText('Pairing code of this browser')).toBeInTheDocument()
    expect(claims).toHaveLength(1)
  })

  it('reads in Japanese', async () => {
    land({ claim: SEAT }, { locale: 'ja' })
    expect(await screen.findByRole('heading', { level: 1, name: 'このコードを、招いた人に伝えてください' })).toBeInTheDocument()
    expect(screen.getByText(/を受け取ります/)).toHaveTextContent('Acme の「Carol (finance)」を受け取ります')
    expect(screen.getByText('確認が済むと、このページは自動で先に進みます')).toBeInTheDocument()
    await waitFor(() => expect(screen.getByLabelText('このブラウザの照合コード')).toBeInTheDocument())
  })
})
