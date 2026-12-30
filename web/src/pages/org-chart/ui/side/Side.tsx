import { createContext, useContext, useLayoutEffect, useRef, useState, type ReactNode, type RefObject } from 'react'
import { createPortal } from 'react-dom'
import { useEscape } from '@/shared/whole'
import './side.css'

/** The place beside the open page: null until it is drawn, and none where a part is drawn without the page (a test). */
const Place = createContext<HTMLElement | null | undefined>(undefined)
const Covered = createContext(false)

/** The open page and, beside it, what is opened from it. Where there is no room for the two, that lies over the page. */
export function WithSide({ children, isCovered = false }: { children: ReactNode; isCovered?: boolean }) {
  const [place, setPlace] = useState<HTMLElement | null>(null)
  return (
    <Place.Provider value={place}>
      <div className="units-main">
        <Covered value={isCovered}>{children}</Covered>
        <div ref={setPlace} className="units-side" />
      </div>
    </Place.Provider>
  )
}

interface SideProps {
  /** The title of what is open. */
  label: string
  /** What it was opened from, which has the keyboard again when it closes. */
  opener: RefObject<HTMLElement | null>
  /** Closes it, also at Escape. */
  onClose: () => void
  children: ReactNode
}

/** One thing of the page, open beside it. */
export function Side({ label, opener, onClose, children }: SideProps) {
  const place = useContext(Place)
  const side = useRef<HTMLElement>(null)
  const isCovered = useContext(Covered)
  useEscape(!isCovered, onClose, true)
  useLayoutEffect(() => {
    const drawn = side.current
    return () => {
      const from = document.activeElement
      // The keyboard may have gone on to the page by itself: only one that would be lost with this goes back. Once this is gone, since on a phone the page cannot take it before.
      if (from === null || from === document.body || drawn?.contains(from) === true) queueMicrotask(() => opener.current?.focus({ preventScroll: true }))
    }
  }, [opener, place])
  const drawn = (
    <section ref={side} className="ut-side" aria-label={label}>
      {children}
    </section>
  )
  if (place === undefined) return drawn
  return place === null ? null : createPortal(drawn, place)
}
