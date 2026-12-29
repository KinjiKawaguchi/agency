import { Link } from '@tanstack/react-router'
import type { ReactNode } from 'react'
import { Icon } from '@/icons/Icon'
import './bar.css'

interface PageBarProps {
  org: string
  /** Where the way back goes on a phone, where the page is a screen of its own: the unit whose page it was opened from, or the list. */
  back: { unit?: string | undefined; label: string }
  /** What stands before the name. */
  face?: ReactNode
  /** The name of what is open. None where it is not in the org. */
  title?: string | undefined
  /** On the same line as the name, independent of the width of the place below it. */
  titleBadge?: ReactNode
  /** Where that is in the org, under the name. */
  place?: ReactNode
  /** What stands beside both lines of the title. */
  beside?: ReactNode
  /** What stands at the end, before the button that the screen lays over the bar's own end (UnitsPage.tsx). */
  end?: ReactNode
  /** What stays with the bar under it: the tabs. */
  children?: ReactNode
}

/** The bar over the page of what is open on the chart. It stays in sight while the page scrolls under it. */
export const PageBar = ({ org, back, face, title, titleBadge, place, beside, end, children }: PageBarProps) => (
  <div className="unit-top">
    <header className="unit-head">
      <Link className="icon-button unit-back" to="/org/{-$org}/{-$unit}" params={{ org, unit: back.unit }} title={back.label} aria-label={back.label}>
        <Icon name="back" />
      </Link>
      {face}
      <div className="unit-title">
        {title === undefined ? null : (
          <div className="unit-name-line">
            <h2 title={title}>{title}</h2>
            {titleBadge}
          </div>
        )}
        {place}
      </div>
      {beside}
      <div className="unit-head-end">{end}</div>
    </header>
    {children}
  </div>
)
