import { useEffect } from 'react'
import { onDemand, useOnDemand } from '../lib/loading'
import type { FramedNoticeProps } from './framed-notice'

const framedNotice = onDemand(async () => (await import('./framed-notice')).FramedNotice)

/** Existing words and controls stay available even if the notice's files cannot be loaded. */
export function DeferredFramedNotice(props: FramedNoticeProps) {
  const { part: Notice, ask } = useOnDemand(framedNotice)
  useEffect(() => ask(), [ask])
  if (Notice !== undefined) return <Notice {...props} />
  const { id, className, title, reason, children, actions, isWaiting, isPolite } = props
  return (
    <div id={id} className={className} role={isWaiting || isPolite ? 'status' : 'alert'}>
      <strong>{title}</strong>
      <div>{reason}</div>
      {children}
      {actions}
    </div>
  )
}
