import { createContext, useState, type ReactNode } from 'react'
import './side.css'

/** The place beside the open page: null until it is drawn, and none where a part is drawn without the page (a test). */
export const Place = createContext<HTMLElement | null | undefined>(undefined)
export const Covered = createContext(false)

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
