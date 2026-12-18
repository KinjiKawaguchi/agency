/** The key that sends with Enter, as this machine calls it: Command on an Apple one, Control on the others. */
export const sendKeyOf = (): string => (/Mac|iPhone|iPad/.test(typeof navigator === 'undefined' ? '' : navigator.platform) ? '⌘' : 'Ctrl')

/** What of a key press decides whether it sends: a React event's `nativeEvent` and a DOM `KeyboardEvent` both have it. */
interface KeyPress {
  key: string
  metaKey: boolean
  ctrlKey: boolean
  isComposing: boolean
  keyCode: number
}

/**
 * Whether a key press in a box of words sends them: Cmd or Ctrl with Enter. A plain Enter is a line break, and a key pressed inside an IME composition (keyCode 229
 * on some browsers, which do not set `isComposing`) confirms a conversion: it never sends.
 */
export function isSendKey(press: KeyPress): boolean {
  if (press.isComposing || press.keyCode === 229) return false
  return press.key === 'Enter' && (press.metaKey || press.ctrlKey)
}
