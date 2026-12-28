/** How long a busy browser may put the work off, in ms. */
const LATEST_MS = 200

/**
 * Does `work` once what was just drawn has been painted and the browser has nothing more urgent to do. A browser without `requestIdleCallback` (Safari) does it right after the paint.
 * What it gives back calls the work off, if it has not begun.
 */
export function whenIdle(work: () => void): () => void {
  let callOff = (): void => undefined
  // The frame's own callback runs before its paint, and what it asks for in turn runs after it.
  const frame = window.requestAnimationFrame(() => {
    if (typeof window.requestIdleCallback === 'function') {
      const idle = window.requestIdleCallback(() => work(), { timeout: LATEST_MS })
      callOff = () => window.cancelIdleCallback(idle)
      return
    }
    const timer = setTimeout(work, 0)
    callOff = () => clearTimeout(timer)
  })
  return () => {
    window.cancelAnimationFrame(frame)
    callOff()
  }
}
