import type { ReactNode } from 'react'

/** The filter and the page's own controls share the heading's row. */
export function ListHead({ title, children, end }: { title: ReactNode; children?: ReactNode; end: ReactNode }) {
  return (
    <div className="talk-list-head">
      {title}
      <div className="talk-list-head-end">
        {children}
        {end}
      </div>
    </div>
  )
}
