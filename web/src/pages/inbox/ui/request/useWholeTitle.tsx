import { useLayoutEffect, useState, type ReactNode } from 'react'

/** Whether some of the title is not drawn: it runs past its line, or past the lines there are for it. */
function isCutIn(heading: HTMLElement): boolean {
  if (heading.scrollWidth > heading.clientWidth || heading.scrollHeight > heading.clientHeight) return true
  // Both are whole pixels: a title that is less than one too long is cut all the same.
  const words = document.createRange()
  words.selectNodeContents(heading)
  return typeof words.getBoundingClientRect === 'function' && words.getBoundingClientRect().width > heading.getBoundingClientRect().width
}

/**
 * The whole title as the first line over what the author wrote, only where the head has no room for all of it: the title is part of what is signed, so nothing is sent that could not be read
 * whole. `heading` goes on the head's title, which is watched, since a narrower window or larger letters cut a title that fitted before.
 */
export function useWholeTitle(title: string): { heading: (heading: HTMLElement | null) => void; line: ReactNode } {
  const [heading, setHeading] = useState<HTMLElement | null>(null)
  const [isCut, setCut] = useState(false)
  useLayoutEffect(() => {
    if (heading === null) return
    const read = (): void => setCut(isCutIn(heading))
    read()
    const observer = typeof ResizeObserver === 'undefined' ? undefined : new ResizeObserver(read)
    observer?.observe(heading)
    // The letters of a font that comes late have other widths, on a line that keeps its size.
    document.fonts?.addEventListener('loadingdone', read)
    return () => {
      observer?.disconnect()
      document.fonts?.removeEventListener('loadingdone', read)
    }
  }, [heading, title])
  // A screen reader has the whole title in the head already.
  const line = isCut ? (
    <p className="request-whole-title" aria-hidden="true">
      {title}
    </p>
  ) : null
  return { heading: setHeading, line }
}
