import { PHONE } from '../app/MainNav'

/** Makes the window as narrow as a phone's, where the settings show one pane at a time. The caller gives the window back with what is returned. */
export function phoneWidth(): () => void {
  Object.defineProperty(window, 'matchMedia', {
    value: (query: string) => ({ matches: query === PHONE, media: query, addEventListener: () => undefined, removeEventListener: () => undefined }),
    configurable: true,
  })
  return () => {
    Reflect.deleteProperty(window, 'matchMedia')
  }
}
