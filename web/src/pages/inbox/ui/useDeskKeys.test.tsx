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

describe('the desk’s keys to move and to pick', () => {
  const setup = () => {
    const actions = { onMove: vi.fn(), onPick: vi.fn(), onSend: vi.fn() }
    renderHook(() => useDeskKeys(actions))
    return actions
  }
  const pressIn = (target: Element, key: string): void => {
    document.body.append(target)
    target.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true }))
    target.remove()
  }
  const radio = (): HTMLElement => {
    const one = document.createElement('span')
    one.setAttribute('role', 'radio')
    return one
  }
  const inputOf = (type: string): HTMLInputElement => Object.assign(document.createElement('input'), { type })

  it.each([
    ['a text box', () => document.createElement('textarea')],
    ['a list to choose from', () => document.createElement('select')],
    ['a line of text', () => inputOf('text')],
    ['a search', () => inputOf('search')],
    ['an order of the list', () => radio()],
  ])('leaves j, k and a number to %s, where they are typed', (_name, make) => {
    const actions = setup()
    for (const key of ['j', 'k', '3']) pressIn(make(), key)
    expect(actions.onMove).not.toHaveBeenCalled()
    expect(actions.onPick).not.toHaveBeenCalled()
  })

  it.each([
    ['a checkbox (an option of the box to decide)', () => inputOf('checkbox')],
    ['a button', () => document.createElement('button')],
    ['the page', () => document.createElement('div')],
  ])('moves and picks while the focus is in %s', (_name, make) => {
    const actions = setup()
    pressIn(make(), 'j')
    pressIn(make(), 'k')
    pressIn(make(), '3')
    expect(actions.onMove.mock.calls).toEqual([[1], [-1]])
    expect(actions.onPick.mock.calls).toEqual([[3]])
  })

  it('holds j and k while a sheet is open, and still picks', () => {
    const actions = setup()
    const sheet = Object.assign(document.createElement('div'), { role: 'dialog' })
    sheet.setAttribute('aria-modal', 'true')
    document.body.append(sheet)
    pressIn(document.createElement('div'), 'j')
    pressIn(document.createElement('div'), '2')
    sheet.remove()
    expect(actions.onMove).not.toHaveBeenCalled()
    expect(actions.onPick).toHaveBeenCalledWith(2)
  })

  it('picks only by one digit from 1 to 9, and by no other key', () => {
    const actions = setup()
    for (const key of ['0', '12', 'a1', '1a', 'x', 'Enter']) pressIn(document.createElement('div'), key)
    expect(actions.onPick).not.toHaveBeenCalled()
  })

  it('takes j and k for itself, so that the page does not scroll, and a number not', () => {
    setup()
    const pressed = (key: string): KeyboardEvent => {
      const event = new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true })
      document.body.dispatchEvent(event)
      return event
    }
    expect(pressed('j').defaultPrevented).toBe(true)
    expect(pressed('k').defaultPrevented).toBe(true)
    expect(pressed('1').defaultPrevented).toBe(false)
  })

  it('takes the key to send for itself', () => {
    setup()
    const event = new KeyboardEvent('keydown', { key: 'Enter', metaKey: true, bubbles: true, cancelable: true })
    document.body.dispatchEvent(event)
    expect(event.defaultPrevented).toBe(true)
  })

  it('calls what it was given last, not what it was given when it started', () => {
    const first = { onMove: vi.fn(), onPick: vi.fn(), onSend: vi.fn() }
    const second = { onMove: vi.fn(), onPick: vi.fn(), onSend: vi.fn() }
    const { rerender } = renderHook(({ actions }) => useDeskKeys(actions), { initialProps: { actions: first } })
    rerender({ actions: second })
    pressIn(document.createElement('div'), 'j')
    pressIn(document.createElement('div'), '4')
    expect(first.onMove).not.toHaveBeenCalled()
    expect(first.onPick).not.toHaveBeenCalled()
    expect(second.onMove).toHaveBeenCalledWith(1)
    expect(second.onPick).toHaveBeenCalledWith(4)
  })

  it('does not move or pick with a modifier held', () => {
    const actions = setup()
    for (const init of [{ metaKey: true }, { ctrlKey: true }, { altKey: true }]) {
      document.body.dispatchEvent(new KeyboardEvent('keydown', { key: 'j', bubbles: true, cancelable: true, ...init }))
      document.body.dispatchEvent(new KeyboardEvent('keydown', { key: '1', bubbles: true, cancelable: true, ...init }))
    }
    expect(actions.onMove).not.toHaveBeenCalled()
    expect(actions.onPick).not.toHaveBeenCalled()
  })
})
