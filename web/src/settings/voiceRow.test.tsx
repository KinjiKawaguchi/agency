import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { installRecognition } from '../test/fakeRecognition'
import { renderApp } from '../test/render'
import { createTestNode } from '../test/testDevice'

const PATH = '/settings?item=voice'
const KEY = 'agency.voice'
const stored = (): Record<string, unknown> => JSON.parse(window.localStorage.getItem(KEY) ?? 'null') as Record<string, unknown>
const detail = async () => within(await screen.findByRole('article'))
const open = () => renderApp({ path: PATH, node: createTestNode({}), enrolled: true })

describe('the voice row of the settings', () => {
  let uninstall = (): void => undefined
  beforeEach(() => window.localStorage.clear())
  afterEach(() => uninstall())

  it('is in the input group, says in the list whether voice is on and in which language, and what it is under its heading', async () => {
    uninstall = installRecognition({ onDevice: 'available' })
    open()
    const row = await screen.findByRole('button', { name: /^Voice input/ })
    expect(row).toHaveTextContent('On · English')
    const group = row.closest('.settings-group') as HTMLElement
    expect(within(group).getByRole('heading', { level: 2, name: 'Input' })).toBeInTheDocument()
    expect(await screen.findByRole('heading', { level: 2, name: 'Voice input' })).toBeInTheDocument()
    expect(screen.getByText('What you say is written into the field as text. Nothing is sent until you send it.')).toBeInTheDocument()
  })

  it('says that the browser cannot turn speech into text when it has no recognition, and has no choice to make', async () => {
    open()
    expect(await screen.findByRole('button', { name: /^Voice input/ })).toHaveTextContent('Not available in this browser')
    const inside = await detail()
    expect(await inside.findByText('This browser cannot turn speech into text.')).toBeInTheDocument()
    expect(inside.queryByRole('switch')).not.toBeInTheDocument()
  })

  it('turns voice off and on, keeps it in this browser, and shows the language only while it is on', async () => {
    uninstall = installRecognition({ onDevice: 'available' })
    const user = userEvent.setup()
    open()
    const inside = await detail()
    const voice = await inside.findByRole('switch', { name: 'Voice input' })
    expect(voice).toBeChecked()
    expect(inside.getByRole('group', { name: 'Language you speak in' })).toBeInTheDocument()
    await user.click(voice)
    expect(stored()).toMatchObject({ isOff: true })
    expect(screen.getByRole('button', { name: /^Voice input/ })).toHaveTextContent('Off')
    expect(inside.queryByRole('group', { name: 'Language you speak in' })).not.toBeInTheDocument()
    await user.click(voice)
    expect(stored()).toMatchObject({ isOff: false })
    expect(screen.getByRole('button', { name: /^Voice input/ })).toHaveTextContent('On · English')
  })

  it('keeps the language the owner picks, and the list says it at once', async () => {
    uninstall = installRecognition({ onDevice: 'available' })
    const user = userEvent.setup()
    open()
    const inside = await detail()
    const language = await inside.findByRole('group', { name: 'Language you speak in' })
    expect(within(language).getByRole('button', { name: 'English' })).toHaveAttribute('aria-pressed', 'true')
    await user.click(within(language).getByRole('button', { name: '日本語' }))
    expect(stored()).toMatchObject({ language: 'ja-JP' })
    expect(within(language).getByRole('button', { name: '日本語' })).toHaveAttribute('aria-pressed', 'true')
    expect(screen.getByRole('button', { name: /^Voice input/ })).toHaveTextContent('On · 日本語')
  })

  it('says that the speech is turned into text on the device, and asks for nothing, when the browser does that', async () => {
    uninstall = installRecognition({ onDevice: 'available' })
    open()
    const inside = await detail()
    expect(await inside.findByText('This browser turns what you say into text itself, without sending it away.')).toBeInTheDocument()
    expect(inside.queryByRole('button', { name: 'Agree' })).not.toBeInTheDocument()
    expect(inside.queryByText(/maker’s service/)).not.toBeInTheDocument()
  })

  it('shows what leaves the browser, and asks to agree to it, while voice is on and the browser sends the audio away; once for each language', async () => {
    uninstall = installRecognition({})
    const user = userEvent.setup()
    open()
    const inside = await detail()
    expect(await inside.findByText(/sends what you say to its maker’s service/)).toBeInTheDocument()
    expect(inside.getByText(/Agency never receives the audio/)).toBeInTheDocument()
    await user.click(inside.getByRole('button', { name: 'Agree' }))
    expect(stored()).toMatchObject({ agreedToSend: ['en-US'] })
    expect(inside.queryByRole('button', { name: 'Agree' })).not.toBeInTheDocument()
    expect(inside.getByText('You agreed to this for this language.')).toBeInTheDocument()
    // Another language is another recognition, and may go elsewhere: it asks again.
    await user.click(inside.getByRole('button', { name: '日本語' }))
    expect(await inside.findByRole('button', { name: 'Agree' })).toBeInTheDocument()
    expect(stored()).toMatchObject({ agreedToSend: ['en-US'] })
  })

  it('shows nothing of what leaves the browser while voice is off', async () => {
    uninstall = installRecognition({})
    window.localStorage.setItem(KEY, JSON.stringify({ isOff: true, agreedToSend: [] }))
    open()
    const inside = await detail()
    await inside.findByRole('switch', { name: 'Voice input' })
    expect(inside.queryByText(/maker’s service/)).not.toBeInTheDocument()
    expect(inside.queryByRole('button', { name: 'Agree' })).not.toBeInTheDocument()
  })

  it('says it in Japanese', async () => {
    uninstall = installRecognition({})
    renderApp({ path: PATH, node: createTestNode({}), enrolled: true, locale: 'ja' })
    expect(await screen.findByRole('button', { name: /^声で入力/ })).toHaveTextContent('オン · 日本語')
    const inside = await detail()
    expect(await inside.findByRole('switch', { name: '声で入力' })).toBeChecked()
    expect(inside.getByRole('group', { name: '話す言語' })).toBeInTheDocument()
    expect(await inside.findByText(/ブラウザの提供元のサービスへ送ります/)).toBeInTheDocument()
    await waitFor(() => expect(inside.getByRole('button', { name: '同意する' })).toBeInTheDocument())
    expect(screen.getByText('話した言葉を、入力欄に文字で書き込みます。送るのは、あなたが送るときだけです。')).toBeInTheDocument()
  })
})
