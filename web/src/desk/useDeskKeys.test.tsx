import { renderHook } from '@testing-library/react'
import { useDeskKeys } from './useDeskKeys'

/** The desk's Cmd/Ctrl+Enter, as `document` hears it. */
function press(init: KeyboardEventInit, before?: (event: KeyboardEvent) => void): void {
  const event = new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true, ...init })
  before?.(event)
  document.body.dispatchEvent(event)
}

describe('the desk’s key to send', () => {
  const setup = () => {
    const onSend = vi.fn()
    renderHook(() => useDeskKeys({ onMove: vi.fn(), onPick: vi.fn(), onSend }))
    return onSend
  }

  it('sends with Cmd or Ctrl and Enter, and not with Enter alone', () => {
    const onSend = setup()
    press({ metaKey: true })
    press({ ctrlKey: true })
    press({})
    expect(onSend).toHaveBeenCalledTimes(2)
  })

  it('leaves a key a box took for itself: the box to comment sent its comment, and the box to decide must not send too', () => {
    const onSend = setup()
    press({ metaKey: true }, (event) => event.preventDefault())
    expect(onSend).not.toHaveBeenCalled()
  })

  it('never sends by the Enter of an IME composition', () => {
    const onSend = setup()
    press({ metaKey: true, isComposing: true })
    press({ ctrlKey: true, keyCode: 229 })
    expect(onSend).not.toHaveBeenCalled()
  })
})
