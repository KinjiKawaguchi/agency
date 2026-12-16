import { isSendKey, sendKeyOf } from './sendKey'

const press = (change: Partial<Parameters<typeof isSendKey>[0]>) => ({ key: 'Enter', metaKey: false, ctrlKey: false, isComposing: false, keyCode: 13, ...change })

describe('the key that sends a box of words', () => {
  it.each([
    ['MacIntel', '⌘'],
    ['iPhone', '⌘'],
    ['iPad', '⌘'],
    ['Win32', 'Ctrl'],
    ['Linux x86_64', 'Ctrl'],
  ])('is named from the machine (%s)', (platform, key) => {
    vi.stubGlobal('navigator', { platform })
    expect(sendKeyOf()).toBe(key)
    vi.unstubAllGlobals()
  })

  it('is Cmd or Ctrl with Enter, and a plain Enter is a line break', () => {
    expect(isSendKey(press({ metaKey: true }))).toBe(true)
    expect(isSendKey(press({ ctrlKey: true }))).toBe(true)
    expect(isSendKey(press({}))).toBe(false)
    expect(isSendKey(press({ key: 'a', metaKey: true }))).toBe(false)
  })

  it('is never a key pressed inside an IME composition, whichever way the browser marks it', () => {
    expect(isSendKey(press({ metaKey: true, isComposing: true }))).toBe(false)
    expect(isSendKey(press({ ctrlKey: true, keyCode: 229 }))).toBe(false)
  })
})
