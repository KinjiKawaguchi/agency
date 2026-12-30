import type { ReactNode } from 'react'
import { AlertMark } from './alert-mark'
import './framed-notice.css'

export interface FramedNoticeProps {
  title: string
  reason: ReactNode
  id?: string | undefined
  className?: string
  children?: ReactNode
  actions?: ReactNode
  isWaiting?: boolean
  isPolite?: boolean
}

/** The reason and the available actions stay with the heading of a notice. */
export function FramedNotice({ title, reason, id, className, children, actions, isWaiting = false, isPolite = false }: FramedNoticeProps) {
  return (
    <div id={id} className={className === undefined ? 'framed-notice' : `framed-notice ${className}`} data-waiting={isWaiting || undefined} role={isWaiting || isPolite ? 'status' : 'alert'}>
      <AlertMark />
      <div className="framed-notice-words">
        <strong>{title}</strong>
        <div className="framed-notice-reason">{reason}</div>
        {children}
      </div>
      {actions === undefined ? null : <div className="framed-notice-actions">{actions}</div>}
    </div>
  )
}
