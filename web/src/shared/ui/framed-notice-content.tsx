import type { ReactNode } from 'react'
import { AlertMark } from './alert-mark'

export interface FramedNoticeProps {
  title: string
  reason: ReactNode
  id?: string | undefined
  className?: string
  children?: ReactNode
  actions?: ReactNode
  isWaiting?: boolean
  plainMark?: ReactNode
  isPolite?: boolean
}

/** Keep the same controls mounted while the frame's styles arrive. */
export function FramedNoticeContent({ title, reason, id, className, children, actions, isWaiting = false, plainMark, isPolite = false, isFramed }: FramedNoticeProps & { isFramed: boolean }) {
  const classes = isFramed ? (className === undefined ? 'framed-notice' : `framed-notice ${className}`) : className
  const plain = isWaiting && plainMark !== undefined
  return (
    <div id={id} className={classes} data-waiting={isWaiting || undefined} data-plain={plain || undefined} role={isWaiting || isPolite ? 'status' : 'alert'}>
      {isFramed ? plain ? plainMark : <AlertMark /> : null}
      <div className="framed-notice-words">
        <strong>{title}</strong>
        <div className="framed-notice-reason">{reason}</div>
        {children}
      </div>
      {actions === undefined ? null : <div className="framed-notice-actions">{actions}</div>}
    </div>
  )
}
