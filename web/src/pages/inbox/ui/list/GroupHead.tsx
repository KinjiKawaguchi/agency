import { useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import { Icon } from '@/icons/Icon'
import { PlainButton } from '@/shared/ui/plain-button'

/** Keep rows for the closing animation only. They stop accepting input as soon as the heading folds. */
export function GroupBody({ folded, children }: { folded: boolean; children: ReactNode }) {
  const [shown, setShown] = useState(!folded)
  const body = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => {
    if (!folded) setShown(true)
    else if (!body.current?.getAnimations?.().length) setShown(false)
  }, [folded])
  if (folded && !shown) return null
  return (
    <div ref={body} className="inbox-group-body" inert={folded} onAnimationEnd={(event) => {
      if (folded && event.target === event.currentTarget) setShown(false)
    }}>
      <div>{children}</div>
    </div>
  )
}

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
