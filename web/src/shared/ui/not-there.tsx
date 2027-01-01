import type { ReactNode } from 'react'
import './not-there.css'

/** Says that what an address names is not there: one line, which may be a mark that says more, and the way on, which is a link. */
export function NotThere({ line, children }: { line: ReactNode; children?: ReactNode }) {
  return (
    <div className="not-there" role="alert">
      <p>
        <strong>{line}</strong>
      </p>
      {children}
    </div>
  )
}
