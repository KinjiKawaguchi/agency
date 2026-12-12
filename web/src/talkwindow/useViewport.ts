import { useEffect, useState } from 'react'
import type { Viewport } from './windowPlace'

const sizeOfWindow = (): Viewport => ({ width: window.innerWidth, height: window.innerHeight })

/** How big the browser's window is, and when it changes. */
export function useViewport(): Viewport {
  const [size, setSize] = useState(sizeOfWindow)
  useEffect(() => {
    const onResize = (): void => setSize((now) => {
      const next = sizeOfWindow()
      return now.width === next.width && now.height === next.height ? now : next
    })
    window.addEventListener('resize', onResize)
    return () => window.removeEventListener('resize', onResize)
  }, [])
  return size
}
