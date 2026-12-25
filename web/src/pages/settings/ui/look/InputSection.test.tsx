import { act, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { installRecognition } from '@/test/fakeRecognition'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'

const KEY = 'agency.voice'
const stored = (): Record<string, unknown> => JSON.parse(window.localStorage.getItem(KEY) ?? 'null') as Record<string, unknown>
const open = (locale?: 'ja') => renderApp({ path: '/settings?item=look', node: createTestNode({}), enrolled: true, ...(locale === undefined ? {} : { locale }) })
const section = async (name = 'Input') => within(await screen.findByRole('region', { name }))

describe('voice input, in the settings', () => {
  let uninstall = (): void => undefined
  beforeEach(() => window.localStorage.clear())
  afterEach(() => uninstall())

  it('says that the browser cannot turn speech into text when it has no recognition, and cannot be turned on', async () => {
    open()
    const inside = await section()
    const voice = await inside.findByRole('switch', { name: 'Voice input' })
    expect(voice).toHaveAccessibleDescription('This browser cannot turn speech into text.')
    expect(voice).toHaveAttribute('aria-disabled', 'true')
    expect(voice).not.toBeChecked()
    expect(inside.queryByRole('group')).not.toBeInTheDocument()
  })

  it('turns voice off and on, keeps it in this browser, and offers the language only while it is on', async () => {
    uninstall = installRecognition({ onDevice: 'available' })
    const user = userEvent.setup()
    open()
    const inside = await section()
    const voice = await inside.findByRole('switch', { name: 'Voice input' })
    expect(voice).toBeChecked()
    expect(voice).not.toHaveAttribute('aria-describedby')
    expect(inside.getByRole('group', { name: 'Language you speak in' })).toBeInTheDocument()
    await user.click(voice)
    expect(stored()).toMatchObject({ isOff: true })
    expect(inside.queryByRole('group', { name: 'Language you speak in' })).not.toBeInTheDocument()
    await user.click(voice)
    expect(stored()).toMatchObject({ isOff: false })
    expect(inside.getByRole('group', { name: 'Language you speak in' })).toBeInTheDocument()
  })

  it('keeps the language the owner picks', async () => {
    uninstall = installRecognition({ onDevice: 'available' })
    const user = userEvent.setup()
    open()
    const language = within(await (await section()).findByRole('group', { name: 'Language you speak in' }))
    expect(language.getByRole('button', { name: 'English' })).toHaveAttribute('aria-pressed', 'true')
    await user.click(language.getByRole('button', { name: '日本語' }))
    expect(stored()).toMatchObject({ language: 'ja-JP' })
    expect(language.getByRole('button', { name: '日本語' })).toHaveAttribute('aria-pressed', 'true')
  })

  it('asks for nothing when the browser turns the speech into text itself', async () => {
    uninstall = installRecognition({ onDevice: 'available' })
    open()
    const inside = await section()
    await inside.findByRole('switch', { name: 'Voice input' })
    // The browser's answer is a promise that is already kept: once it is read, whatever it leads to is drawn.
    await act(async () => {})
    expect(inside.queryByRole('button', { name: 'Agree' })).not.toBeInTheDocument()
  })

  it('asks to agree while voice is on and the browser sends the speech away, once for each language', async () => {
    uninstall = installRecognition({})
    const user = userEvent.setup()
    open()
    const inside = await section()
    await user.click(await inside.findByRole('button', { name: 'Agree' }))
    expect(stored()).toMatchObject({ agreedToSend: ['en-US'] })
    expect(inside.queryByText('Send your speech to the browser’s maker')).not.toBeInTheDocument()
    // Another language is another recognition, and may go elsewhere: it asks again.
    await user.click(inside.getByRole('button', { name: '日本語' }))
    expect(await inside.findByRole('button', { name: 'Agree' })).toBeInTheDocument()
    expect(stored()).toMatchObject({ agreedToSend: ['en-US'] })
  })

  it('asks for nothing while voice is off', async () => {
    uninstall = installRecognition({})
    window.localStorage.setItem(KEY, JSON.stringify({ isOff: true, agreedToSend: [] }))
    open()
    const inside = await section()
    expect(await inside.findByRole('switch', { name: 'Voice input' })).not.toBeChecked()
    expect(inside.queryByRole('button', { name: 'Agree' })).not.toBeInTheDocument()
  })

  it('says it in Japanese', async () => {
    uninstall = installRecognition({})
    open('ja')
    const inside = await section('入力')
    expect(await inside.findByRole('switch', { name: '声で入力' })).toBeChecked()
    expect(inside.getByRole('group', { name: '話す言語' })).toBeInTheDocument()
    expect(await inside.findByRole('button', { name: '同意する' })).toBeInTheDocument()
    expect(inside.getByText('音声をブラウザの提供元に送る')).toBeInTheDocument()
  })
})
