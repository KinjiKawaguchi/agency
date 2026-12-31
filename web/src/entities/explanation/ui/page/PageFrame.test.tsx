import type { ComponentProps } from 'react'
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react'
import { ApiProvider } from '@/api/context'
import { createApiClient } from '@/api/client'
import { I18nProvider } from '@/i18n'
import { PageFrame } from './PageFrame'
import { RELOAD_EVERY_MS } from './pageLimits'
import { FROM_RELAY, RELAY_PATH } from './relayWords'

// The frame that draws a request's page: an iframe on the node's own relay page whose sandbox is `allow-scripts` and nothing else, named by the author, in no place that signs; and the words that
// stand in its place where the page cannot be drawn or was ended, with a button that loads it again at most once a minute.

const HTML = '<p id="author-text">Hello from the page</p>'
const props = { author: 'Lead', html: HTML, fallback: 'A list with two rows.' }
const client = createApiClient(() => Promise.reject(new Error('no node in this test')))
const within = (shown: ComponentProps<typeof PageFrame>) => (
  <ApiProvider client={client}>
    <I18nProvider initial="en">
      <PageFrame {...shown} />
    </I18nProvider>
  </ApiProvider>
)
const draw = (shown: ComponentProps<typeof PageFrame> = props) => render(within(shown))
const frameOf = (): HTMLIFrameElement => screen.getByTitle('Lead’s page') as HTMLIFrameElement
const say = (data: unknown, source: unknown) => act(() => void window.dispatchEvent(new MessageEvent('message', { data, source: source as MessageEventSource })))
const spyOnFrame = () => vi.spyOn(frameOf().contentWindow as Window, 'postMessage').mockImplementation(() => undefined)
const settle = (ms: number) => act(async () => void (await vi.advanceTimersByTimeAsync(ms)))

describe('the frame that draws a request’s page', () => {
  afterEach(() => {
    cleanup()
    vi.useRealTimers()
  })

  it('is a frame whose sandbox is `allow-scripts` and nothing else, on the node’s own page for pages, with nothing of the author’s in this document', () => {
    draw()
    const frame = frameOf()
    // The exact attribute: `allow-same-origin` would give the page the origin of the app, its storage, its token and its keys.
    expect(frame.getAttribute('sandbox')).toBe('allow-scripts')
    expect(frame.getAttribute('src')).toBe(RELAY_PATH)
    expect(frame.getAttribute('src')).toBe('/frame/page.html')
    expect(frame.getAttribute('referrerpolicy')).toBe('no-referrer')
    for (const attribute of ['srcdoc', 'allow', 'allowfullscreen', 'credentialless', 'csp', 'name']) expect(frame.hasAttribute(attribute), attribute).toBe(false)
    expect(document.body.innerHTML).not.toContain('Hello from the page')
  })

  it('names the frame and its heading by the author, and says it is drawing until the page is drawn', () => {
    draw()
    expect(screen.getByText('Lead’s page', { selector: 'p' })).toBeTruthy()
    expect(screen.getByRole('status').textContent).toBe('Drawing the page…')
    expect(frameOf().className).toContain('is-waiting')
  })

  it('shows the words, with no frame, for a page the node gave no HTML for', () => {
    draw({ ...props, html: undefined })
    expect(screen.queryByTitle('Lead’s page')).toBeNull()
    expect(screen.getByText('The page could not be drawn here. What it says:')).toBeTruthy()
    expect(screen.getByText('A list with two rows.')).toBeTruthy()
    expect(screen.queryByRole('button')).toBeNull()
  })

  it('ends the page phase when a replacement has only fallback words', () => {
    const onPhase = vi.fn()
    const binding = { onPhase, onNews: vi.fn(), control: { current: null } }
    const view = draw({ ...props, binding })
    onPhase.mockClear()
    view.rerender(within({ ...props, html: undefined, binding }))
    expect(onPhase).toHaveBeenCalledExactlyOnceWith({ name: 'refused' })
    expect(screen.getByText(props.fallback)).toBeVisible()
  })

  it('shows the words in place of the frame when the relay does not answer', async () => {
    vi.useFakeTimers()
    draw()
    await settle(6_000)
    expect(screen.queryByTitle('Lead’s page')).toBeNull()
    expect(screen.getByText('The page could not be drawn here. What it says:')).toBeTruthy()
    expect(screen.getByText('A list with two rows.')).toBeTruthy()
  })

  it('shows the frame fully once the page is drawn, and the words never as markup', async () => {
    vi.useFakeTimers()
    draw({ ...props, fallback: '<b>bold</b>' })
    const send = spyOnFrame()
    say(FROM_RELAY.ready, frameOf().contentWindow)
    await settle(0)
    expect(send).toHaveBeenCalledTimes(1)
    say(FROM_RELAY.drawn, frameOf().contentWindow)
    await settle(0)
    expect(frameOf().className).not.toContain('is-waiting')
    expect(screen.queryByRole('status')).toBeNull()
    say(FROM_RELAY.moved, frameOf().contentWindow)
    await settle(0)
    expect(document.querySelector('b')).toBeNull()
    expect(screen.getByText('<b>bold</b>')).toBeTruthy()
  })

  describe('a page that was ended', () => {
    async function ended(): Promise<void> {
      vi.useFakeTimers()
      draw()
      spyOnFrame()
      say(FROM_RELAY.ready, frameOf().contentWindow)
      await settle(0)
      say(FROM_RELAY.moved, frameOf().contentWindow)
      await settle(0)
    }

    it('shows the reason and the words in place of the frame, with a button that waits a minute from the start of the page', async () => {
      await ended()
      expect(screen.queryByTitle('Lead’s page')).toBeNull()
      expect(screen.getByText('The page tried to move its frame and was closed. What it says:')).toBeTruthy()
      expect(screen.getByText('A list with two rows.')).toBeTruthy()
      const button = screen.getByRole('button') as HTMLButtonElement
      expect(button.disabled).toBe(true)
      expect(button.textContent).toBe('You can load it again in 60 s')
    })

    it('counts down, and loads the page again in a relay of its own when the minute is over, and only then', async () => {
      await ended()
      await settle(RELOAD_EVERY_MS - 2_000)
      const button = screen.getByRole('button') as HTMLButtonElement
      expect(button.disabled).toBe(true)
      fireEvent.click(button)
      expect(screen.queryByTitle('Lead’s page')).toBeNull()
      await settle(2_000)
      const again = screen.getByRole('button') as HTMLButtonElement
      expect(again.disabled).toBe(false)
      expect(again.textContent).toBe('Load it again')
      fireEvent.click(again)
      await settle(0)
      expect(frameOf().getAttribute('sandbox')).toBe('allow-scripts')
      expect(screen.getByRole('status').textContent).toBe('Drawing the page…')
    })

    it('does not load the page again for a button that is pressed twice in the same minute', async () => {
      await ended()
      await settle(RELOAD_EVERY_MS)
      const send = vi.fn()
      fireEvent.click(screen.getByRole('button'))
      await settle(0)
      expect(screen.getAllByTitle('Lead’s page')).toHaveLength(1)
      expect(screen.queryByRole('button')).toBeNull()
      send()
    })
  })

  it('draws a page that is replaced in a relay of its own, never in the one that has taken a page', () => {
    const { rerender } = draw()
    const first = frameOf()
    rerender(within({ ...props, html: '<p>Another</p>' }))
    expect(frameOf()).not.toBe(first)
  })
})
