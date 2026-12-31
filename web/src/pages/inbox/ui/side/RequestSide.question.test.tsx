import { act, fireEvent, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { installRecognition } from '@/test/fakeRecognition'
import { renderApp } from '@/test/render'
import { warmInbox, warmTalkPages } from '@/test/warmPages'

// Whether the question keeps its keys from what is around it, as it does; the open request must leave them alone all the same.
const question = vi.hoisted(() => ({ holdsItsKeys: true }))
vi.mock('@/shared/voice-consent/useHeldInside', async (importOriginal) => {
  const actual = await importOriginal<typeof import('@/shared/voice-consent/useHeldInside')>()
  return { useHeldInside: (...given: Parameters<typeof actual.useHeldInside>) => ({ ...actual.useHeldInside(...given), ...(question.holdsItsKeys ? {} : { onKeyDown: undefined }) }) }
})

beforeAll(async () => { await Promise.all([warmTalkPages(), warmInbox(), import('./RequestSide')]) })

describe('the question about the voice over a request beside a page', () => {
  let uninstall = (): void => undefined
  beforeEach(() => { uninstall = installRecognition() })
  afterEach(() => {
    uninstall()
    window.localStorage.clear()
  })

  it.each([
    ['as it is', true],
    ['when it hands its keys on', false],
  ])('sends nothing with the key pressed on it %s, and once with a press after its answer', async (_, holdsItsKeys) => {
    question.holdsItsKeys = holdsItsKeys
    const user = userEvent.setup()
    const { node } = renderApp({ path: '/talk?request=' + encodeURIComponent('acme:app:r-20261124-113000-c3d4'), confirmBefore: false })
    const side = within(await screen.findByRole('complementary', { name: 'Add a second frontend agent' }))
    await user.click(await side.findByRole('checkbox', { name: /Approve/ }))
    const pressed = vi.fn()
    side.getByRole('button', { name: 'Decide with “Approve”' }).addEventListener('click', pressed)
    await user.click(await side.findByRole('button', { name: 'Voice input' }))
    const asked = await screen.findByRole('alertdialog')
    const agree = within(asked).getByRole('button', { name: 'Agree and turn on' })
    for (const place of [asked, agree]) fireEvent.keyDown(place, { key: 'Enter', ctrlKey: true })
    expect(pressed).not.toHaveBeenCalled()
    expect(asked).toBeVisible()
    await user.click(agree)
    await user.keyboard('{Control>}{Enter}{/Control}')
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    await act(async () => new Promise((resolve) => setTimeout(resolve, 100)))
    expect(node.decisions()).toHaveLength(1)
  })
})
