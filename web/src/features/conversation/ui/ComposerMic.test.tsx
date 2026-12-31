import { render, screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { I18nProvider } from '@/i18n'
import { ToastProvider } from '@/shared/Toasts'
import { installRecognition } from '@/test/fakeRecognition'
import { ComposerMic } from './ComposerMic'

const files = vi.hoisted(() => ({ asked: 0, areHere: false }))
vi.mock('@/shared/lib/loading', async () => {
  const { useOnDemand } = await vi.importActual<typeof import('@/shared/lib/loading')>('@/shared/lib/loading')
  const Mic = () => <button type="button">the microphone itself</button>
  // The files as they come or not, with no wait between the tries of `askAgain`.
  const onDemand = () => ({
    now: () => (files.areHere ? Mic : undefined),
    load: async () => {
      files.asked += 1
      if (!files.areHere) throw new Error('no connection')
    },
  })
  return { useOnDemand, onDemand }
})

const draw = () =>
  render(
    <I18nProvider initial="en">
      <ToastProvider>
        <ComposerMic place="a" notice={null} onWords={() => undefined} onInterim={() => undefined} />
      </ToastProvider>
    </I18nProvider>,
  )

describe('the microphone beside a message', () => {
  let uninstall = (): void => undefined
  beforeEach(() => {
    files.asked = 0
    files.areHere = false
  })
  afterEach(() => uninstall())

  it('asks for no files in a browser that has no recognition', () => {
    draw()
    expect(files.asked).toBe(0)
    expect(screen.queryByRole('button')).not.toBeInTheDocument()
  })

  it('stands there when its files did not come, and a press asks for them again and says it when that fails too', async () => {
    uninstall = installRecognition({})
    const user = userEvent.setup()
    draw()
    const mic = await screen.findByRole('button', { name: 'Voice input' })
    expect(screen.queryByText('This part could not be loaded.')).not.toBeInTheDocument()
    await user.click(mic)
    expect(await screen.findByText('This part could not be loaded.')).toBeInTheDocument()
    files.areHere = true
    await user.click(await screen.findByRole('button', { name: 'Voice input' }))
    expect(await screen.findByRole('button', { name: 'the microphone itself' })).toBeInTheDocument()
    await waitFor(() => expect(files.asked).toBe(2))
  })
})
