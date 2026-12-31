import { screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { createMockNode } from '@/mock/node'
import { memoryKeyStore, renderApp } from '@/test/render'
import { forgetClaimCode } from '../model/claimCode'

// What the claim page says when the node did not take the seat (#2277): in the app's words by what the node answered, after the page's own sentence; the node's own text
// shows only as the quoted reason of a refusal (400). The page's sentences for the refusals it knows (403, 404, 409, 410) stay its own.

const CODE = 'k3JfA9xQ2mVb7LzP'
const SEAT = { code: CODE, seat: 'Carol (finance)', org: 'Acme' }
const PROBE = 'Only the owner of this team sets it.'
const json = (body: unknown, status: number) => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })

const everythingSaid = (): string =>
  [document.body.textContent ?? '', ...Array.from(document.querySelectorAll('[aria-label],[title]')).flatMap((element) => [element.getAttribute('aria-label') ?? '', element.getAttribute('title') ?? ''])].join('\n')

/** The page landed on with a code, the node answering every request with `answer`. */
function claimAnswered(answer: () => Promise<Response>, locale: 'en' | 'ja') {
  window.sessionStorage.setItem('agency.claimCode', CODE)
  const node = createMockNode({ claim: SEAT })
  let asked = 0
  const client = createApiClient(() => {
    asked += 1
    return answer()
  })
  renderApp({ path: '/claim/continue', node, client, enrolled: false, keyStore: memoryKeyStore(), locale })
  return { asked: () => asked }
}

afterEach(() => forgetClaimCode())

type Said = { en: string; ja: string }
const HEAD: Said = { en: 'The seat could not be taken. ', ja: '招待を受けられませんでした。' }
const COULD_NOT_ANSWER: Said = { en: `${HEAD.en}The node could not answer just now. Try again in a moment.`, ja: `${HEAD.ja}ノードがいま、答えを返せませんでした。少し待って、もう一度試してください。` }

/** Status, what the page says, and whether the code is kept with a button to try again. */
const ANSWERS: ReadonlyArray<[string, () => Promise<Response>, Said, boolean]> = [
  ['no answer', () => Promise.reject(new TypeError(PROBE)), { en: 'The node cannot be reached. Try again in a moment.', ja: 'ノードに接続できません。少し待って、もう一度試してください。' }, true],
  ['403', async () => json({ error: PROBE }, 403), { en: 'This link was made for another address. Sign in with the address it was sent to.', ja: 'このリンクは、別のアドレス用です。リンクが送られたアドレスでサインインしてください。' }, true],
  ['404', async () => json({ error: PROBE }, 404), { en: 'This link is not valid, or it was already used. Ask the person who invited you for a new one.', ja: 'このリンクは正しくないか、すでに使われています。招いた人に、新しいリンクを頼んでください。' }, false],
  ['409', async () => json({ error: PROBE }, 409), { en: 'This seat, or the key of this browser, is already taken. Ask the person who invited you.', ja: 'この招待か、このブラウザの鍵は、すでに使われています。招いた人に聞いてください。' }, false],
  ['413', async () => json({ error: PROBE }, 413), { en: `${HEAD.en}This is too large for the node to take. Make it smaller.`, ja: `${HEAD.ja}大きすぎて、ノードが受け取れません。小さくしてください。` }, false],
  ['429', async () => json({ error: PROBE }, 429), { en: `${HEAD.en}The node is limiting how fast it takes this. Wait a moment, then try again.`, ja: `${HEAD.ja}ノードが、受け付ける速さを抑えています。少し待って、もう一度試してください。` }, true],
  ['408', async () => json({ error: PROBE }, 408), COULD_NOT_ANSWER, true],
  ['425', async () => json({ error: PROBE }, 425), COULD_NOT_ANSWER, true],
  ['500', async () => json({ error: PROBE }, 500), COULD_NOT_ANSWER, true],
  ['503', async () => json({ error: PROBE }, 503), COULD_NOT_ANSWER, true],
  ['422 (another 4xx)', async () => json({ error: PROBE }, 422), { en: `${HEAD.en}The node did not accept it.`, ja: `${HEAD.ja}ノードが受け付けませんでした。` }, false],
]

describe('what the claim page says when the node did not take the seat', () => {
  describe.each(['en', 'ja'] as const)('in %s', (locale) => {
    it.each(ANSWERS)('says what the node answered in our words, never the node’s own (%s)', async (_status, answer, said, canTryAgain) => {
      claimAnswered(answer, locale)
      expect(await screen.findByRole('alert')).toHaveTextContent(said[locale], { normalizeWhitespace: false })
      expect(everythingSaid()).not.toContain(PROBE)
      expect(screen.queryByRole('button', { name: locale === 'en' ? 'Try again' : 'もう一度試す' }) !== null).toBe(canTryAgain)
      expect(window.sessionStorage.getItem('agency.claimCode')).toBe(canTryAgain ? CODE : null)
    })

    it('shows the node’s reason, quoted, after the page’s sentence when it refused with a 400', async () => {
      claimAnswered(async () => json({ error: PROBE }, 400), locale)
      const quoted = locale === 'en' ? `${HEAD.en}The node did not accept it: “${PROBE}”` : `${HEAD.ja}ノードが受け付けませんでした: 「${PROBE}」`
      expect(await screen.findByRole('alert')).toHaveTextContent(quoted, { normalizeWhitespace: false })
      expect(screen.queryByRole('button')).not.toBeInTheDocument()
      expect(window.sessionStorage.getItem('agency.claimCode')).toBeNull()
    })
  })

  it('says the key of this browser could not be made, with the browser’s reason, and sends no claim', async () => {
    window.sessionStorage.setItem('agency.claimCode', CODE)
    const node = createMockNode({ claim: SEAT })
    let claims = 0
    const client = createApiClient((request) => {
      if (request.method === 'POST' && new URL(request.url, 'http://mock.local').pathname.includes('claim')) claims += 1
      return node.handle(request)
    })
    const keyStore = { load: () => Promise.reject(new Error('the key store is locked')), save: () => Promise.resolve() }
    renderApp({ path: '/claim/continue', node, client, enrolled: false, keyStore })
    expect(await screen.findByRole('alert')).toHaveTextContent('The key of this browser could not be made: the key store is locked')
    expect(screen.queryByText(/The seat could not be taken/)).not.toBeInTheDocument()
    expect(screen.queryByRole('button')).not.toBeInTheDocument()
    expect(claims).toBe(0)
  })

  it('refuses to show a code for an earlier claim when this browser’s key cannot be read: there is no key to work it out from', async () => {
    const node = createMockNode({ claim: SEAT })
    window.sessionStorage.setItem('agency.claimCode', CODE)
    const first = renderApp({ path: '/claim/continue', node, enrolled: false, keyStore: memoryKeyStore() })
    await screen.findByLabelText('Pairing code of this browser')
    first.unmount()
    const keyStore = { load: () => Promise.reject(new Error('the key store is locked')), save: () => Promise.resolve() }
    renderApp({ path: '/claim/continue', node, enrolled: false, keyStore })
    expect(await screen.findByRole('alert')).toHaveTextContent('The node holds another key than the one this browser made')
    expect(screen.queryByLabelText('Pairing code of this browser')).not.toBeInTheDocument()
  })

  it('tries the code again from the button after the node could not answer, and takes the seat', async () => {
    let isDown = true
    const node = createMockNode({ claim: SEAT })
    window.sessionStorage.setItem('agency.claimCode', CODE)
    const client = createApiClient(async (request) => (isDown ? json({ error: PROBE }, 503) : node.handle(request)))
    renderApp({ path: '/claim/continue', node, client, enrolled: false, keyStore: memoryKeyStore() })
    expect(await screen.findByRole('alert')).toHaveTextContent(COULD_NOT_ANSWER.en)
    isDown = false
    await userEvent.setup().click(screen.getByRole('button', { name: 'Try again' }))
    expect(await screen.findByText(/Pairing code of this browser|This page moves on by itself/)).toBeInTheDocument()
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
  })
})
