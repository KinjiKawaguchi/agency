import type { ReactNode } from 'react'
import { Icon } from '@/icons/Icon'
import { PlainButton } from '@/shared/ui/plain-button'

interface GroupHeadProps {
  /** The group's picture, beside its name. */
  mark: ReactNode
  label: string
  count: number | undefined
  isFolded: boolean
  onToggle: () => void
  /** What has to be told of the group though it is folded. */
  children?: ReactNode
}

/** The heading of a group of the inbox: its name and how many it holds (which stays when it is folded), and a button that folds it. */
export function GroupHead({ mark, label, count, isFolded, onToggle, children }: GroupHeadProps) {
  return (
    <h2 className="inbox-group-head">
      <PlainButton look="bare" aria-expanded={!isFolded} onClick={onToggle}>
        <span className="inbox-group-arrow">
          <Icon name="open" />
        </span>
        {mark}
        <span>{label}</span>
        {count === undefined ? null : <span className="count">{count}</span>}
        {children}
      </PlainButton>
    </h2>
  )
}
