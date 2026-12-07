import type { ReactNode } from 'react'
import './orgChip.css'

interface OrgChipProps {
  children: ReactNode
  isPressed: boolean
  /** An org as a whole is set in bold, against its teams. */
  isOrg?: boolean
  onToggle: () => void
}

/** One choice of a place filter: an org (all its teams) or a team, pressed while it narrows the screen. */
export function OrgChip({ children, isPressed, isOrg = false, onToggle }: OrgChipProps) {
  return (
    <button type="button" className={isOrg ? 'org-chip is-org' : 'org-chip'} aria-pressed={isPressed} onClick={onToggle}>
      {children}
    </button>
  )
}
