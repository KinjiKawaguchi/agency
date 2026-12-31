import type { ReactNode } from 'react'
import './not-there.css'

/** Says that what an address names is not there: one line, what can be said about it behind a mark, and the way on, which is a link. */
export function NotThere({ line, about, children }: { line: string; about?: ReactNode; children?: ReactNode }) {
  return (
    <div className="not-there" role="alert">
      <p>
        <strong>{line}</strong>
        {about}
      </p>
      {children}
    </div>
  )
}
