import { act, fireEvent, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createPortal } from 'react-dom'
import { installRecognition } from '@/test/fakeRecognition'
import { renderApp } from '@/test/render'
import { warmInbox, warmTalkPages } from '@/test/warmPages'

const question = vi.hoisted(() => ({ holdsItsKeys: true }))
vi.mock('@/shared/voice-consent', async (importOriginal) => {
  const actual = await importOriginal<typeof import('@/shared/voice-consent')>()
  /** The question in its place, or one drawn elsewhere on the page as it is, that lets React hand its keys on. */
  const VoiceQuestion = (props: Parameters<typeof actual.VoiceQuestion>[0]) => {
    if (question.holdsItsKeys) return <actual.VoiceQuestion {...props} />
    return props.isOpen ? createPortal(<div role="alertdialog"><button onClick={props.onAgree}>Agree and turn on</button></div>, document.body) : null
  }
  return { ...actual, VoiceQuestion }
})

beforeAll(async () => { await Promise.all([warmTalkPages(), warmInbox(), import('./RequestSide')]) })

describe('the question about the voice over a request beside a page', () => {
  let uninstall = (): void => undefined
  beforeEach(() => { uninstall = installRecognition() })
  afterEach(() => {
    uninstall()
    window.localStorage.clear()
  })

  /** Approve picked beside the talk and the question opened; `pressed` hears the button that sends. */
  async function asked() {
    const user = userEvent.setup()
    const { node } = renderApp({ path: '/talk?request=' + encodeURIComponent('acme:app:r-20261124-113000-c3d4'), confirmBefore: false })
    const side = within(await screen.findByRole('complementary', { name: 'Add a second frontend agent' }))
    await user.click(await side.findByRole('checkbox', { name: /Approve/ }))
    const pressed = vi.fn()
    side.getByRole('button', { name: 'Decide with “Approve”' }).addEventListener('click', pressed)
    await user.click(await side.findByRole('button', { name: 'Voice input' }))
    const dialog = await screen.findByRole('alertdialog')
    return { user, node, pressed, dialog, agree: within(dialog).getByRole('button', { name: 'Agree and turn on' }) }
  }

  it.each([
    ['holds its keys', true],
    ['hands its keys on', false],
  ])('sends nothing with the key pressed on a question that %s', async (_, holdsItsKeys) => {
    question.holdsItsKeys = holdsItsKeys
    const { node, pressed, dialog, agree } = await asked()
    for (const place of [dialog, agree]) fireEvent.keyDown(place, { key: 'Enter', ctrlKey: true })
    expect(pressed).not.toHaveBeenCalled()
    expect(dialog).toBeVisible()
    expect(node.decisions()).toHaveLength(0)
  })

  it('sends once with one press right after its answer', async () => {
    question.holdsItsKeys = true
    const { user, node, agree } = await asked()
    await user.click(agree)
    await user.keyboard('{Control>}{Enter}{/Control}')
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    await act(async () => new Promise((resolve) => setTimeout(resolve, 100)))
    expect(node.decisions()).toHaveLength(1)
  })
})
