import type { ReactNode } from 'react'
import { Icon } from '@/icons/Icon'
import { AlertMark } from '@/shared/ui/alert-mark'
import './sentCard.css'

interface SentCardProps {
  /** What was sent, or that it could not be. */
  title: string
  isFailed?: boolean
  isWaiting?: boolean
  /** It waits for something that only the viewer can do. */
  isHeldUp?: boolean
  action?: ReactNode
  /** The words sent with it, or why it could not be sent. */
  children?: ReactNode
}

/** What came of what the viewer sent, over what it was about: a green check that draws itself, or the mark of what went wrong. */
export function SentCard({ title, isFailed = false, isWaiting = false, isHeldUp = false, children, action }: SentCardProps) {
  return (
    <div className={`sent-card${isFailed ? ' is-failed' : isWaiting ? ' is-waiting' : ''}${isHeldUp ? ' is-held-up' : ''}`} role={isFailed ? undefined : 'status'}>
      {isFailed || isHeldUp ? <AlertMark /> : isWaiting ? <Icon name="info" /> : (
        <svg className="sent-mark" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
          <circle cx="12" cy="12" r="9" pathLength="1" />
          <path d="M8 12.4l2.800 2.800L16 9.600" pathLength="1" />
        </svg>
      )}
      <span>
        <b>{title}</b>
        {children}
      </span>
      {action}
    </div>
  )
}
