import { waitFor } from '@testing-library/react'

/**
 * Watches for the app to start listening to a page's relay: call it before rendering, and wait for what it returns before saying the relay's first word. The frame is in the
 * document before the effect that listens has run, so a word said as soon as the frame is found may be heard by nobody.
 */
export function watchForRelayListener(): () => Promise<void> {
  const added = vi.spyOn(window, 'addEventListener')
  added.mockClear()
  return async () => {
    await waitFor(() => expect(added.mock.calls.some(([kind]) => kind === 'message')).toBe(true))
    added.mockRestore()
  }
}
