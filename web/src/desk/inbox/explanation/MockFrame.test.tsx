import { act, cleanup, render, screen } from '@testing-library/react'
import { I18nProvider } from '../../../i18n'
import { fingerprintOf, MockFrame, READY_WAIT_MS, READY_WORD, RELAY_PATH } from './MockFrame'

const html = '<p style="color:red">A mock</p>'
const props = { title: 'Screen A', author: 'Lead', html, fallback: 'A list with two rows.' }
const draw = (shown = props) => render(<I18nProvider initial="en"><MockFrame {...shown} /></I18nProvider>)
const frameOf = (): HTMLIFrameElement => screen.getByTitle('Lead’s mock') as HTMLIFrameElement
/** What the frame's page says to the app, as the browser delivers it: the page's window is the source. */
const say = (data: unknown, source: unknown) => act(() => void window.dispatchEvent(new MessageEvent('message', { data, source: source as MessageEventSource })))
const spyOnFrame = () => vi.spyOn(frameOf().contentWindow as Window, 'postMessage').mockImplementation(() => undefined)

describe('the frame that draws a request’s mock', () => {
  afterEach(() => vi.useRealTimers())

  it('is a frame whose sandbox is `allow-scripts` and nothing else, on the node’s own page for mocks, with no document of the author’s in it', () => {
    draw()
    const frame = frameOf()
    // The exact attribute: `allow-same-origin` would give the page the origin of the app, its storage, its token and its keys.
    expect(frame.getAttribute('sandbox')).toBe('allow-scripts')
    expect(frame.getAttribute('src')).toBe(RELAY_PATH)
    expect(frame.getAttribute('src')).toBe('/frame/mock.html')
    expect(frame.hasAttribute('srcdoc')).toBe(false)
    expect(frame.getAttribute('referrerpolicy')).toBe('no-referrer')
    expect(document.body.innerHTML).not.toContain('A mock')
  })

  it('has no `allow` attribute, so the framed page may start no sound without a press (never `allow="autoplay"`)', () => {
    draw()
    expect(frameOf().hasAttribute('allow')).toBe(false)
  })

  it('sends the mock once, as one string, to the frame’s own window, when that window says it is ready', async () => {
    draw()
    const send = spyOnFrame()
    say(READY_WORD, frameOf().contentWindow)
    expect(send).toHaveBeenCalledTimes(1)
    const [message, target] = send.mock.calls[0] as [string, string]
    expect(typeof message).toBe('string')
    expect(JSON.parse(message)).toEqual({ html, fallback: props.fallback })
    expect(target).toBe('*')
    // A second ready word, from the same window, sends nothing more.
    say(READY_WORD, frameOf().contentWindow)
    expect(send).toHaveBeenCalledTimes(1)
  })

  it('believes nothing from any other window, and nothing but the one word from its own', () => {
    draw()
    const send = spyOnFrame()
    say(READY_WORD, window)
    say(READY_WORD, window.parent)
    say(READY_WORD, null)
    say('something else', frameOf().contentWindow)
    say({ ready: true }, frameOf().contentWindow)
    say(`${READY_WORD} `, frameOf().contentWindow)
    expect(send).not.toHaveBeenCalled()
  })

  it('shows the frame only once the page has answered, and the words in its place when it never does', () => {
    vi.useFakeTimers()
    draw()
    expect(frameOf().className).toContain('is-waiting')
    expect(screen.getByRole('status')).toHaveTextContent('Drawing the mock…')
    act(() => void vi.advanceTimersByTime(READY_WAIT_MS + 1))
    expect(screen.queryByTitle('Lead’s mock')).not.toBeInTheDocument()
    expect(screen.getByText('The mock could not be drawn here. What it shows:')).toBeInTheDocument()
    expect(screen.getByText('A list with two rows.')).toBeInTheDocument()
  })

  it('keeps the frame, and does not fall back, once the page has answered', () => {
    vi.useFakeTimers()
    draw()
    spyOnFrame()
    say(READY_WORD, frameOf().contentWindow)
    expect(frameOf().className).not.toContain('is-waiting')
    act(() => void vi.advanceTimersByTime(READY_WAIT_MS * 2))
    expect(frameOf()).toBeInTheDocument()
    expect(screen.queryByText('A list with two rows.')).not.toBeInTheDocument()
  })

  it('draws a mock that is replaced in a new frame, since the page takes one mock, once', () => {
    const view = draw()
    const first = frameOf()
    view.rerender(<I18nProvider initial="en"><MockFrame {...props} html="<p>Another</p>" /></I18nProvider>)
    expect(frameOf()).not.toBe(first)
    expect(fingerprintOf('a')).not.toBe(fingerprintOf('b'))
  })

  it('has a heading that says whose mock it is, and names the frame by the same words, in the viewer’s language', () => {
    draw()
    expect(screen.getByText('Lead’s mock')).toHaveClass('inbox-exp-title')
    expect(frameOf()).toHaveAttribute('title', 'Lead’s mock')
    cleanup()
    render(<I18nProvider initial="ja"><MockFrame {...props} author="リード" /></I18nProvider>)
    expect(screen.getByText('リード のモック')).toBeInTheDocument()
    expect(screen.getByTitle('リード のモック')).toBeInTheDocument()
  })

  it('says the heading and the part’s own title with the words when the frame cannot be drawn', () => {
    vi.useFakeTimers()
    draw()
    act(() => void vi.advanceTimersByTime(READY_WAIT_MS + 1))
    expect(screen.getByText('Lead’s mock')).toBeInTheDocument()
    expect(screen.getByText('Screen A')).toBeInTheDocument()
    expect(screen.getByText('A list with two rows.')).toBeInTheDocument()
  })
})
