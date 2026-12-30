import { useEffect } from 'react'
import { onDemand, useOnDemand } from '../lib/loading'
import { FramedNoticeContent, type FramedNoticeProps } from './framed-notice-content'

const frameStyle = onDemand(async () => {
  await import('./framed-notice.css')
  return true
})

/** Existing words and controls stay available even if the notice's files cannot be loaded. */
export function DeferredFramedNotice(props: FramedNoticeProps) {
  const { part: isReady, ask } = useOnDemand(frameStyle)
  useEffect(() => ask(), [ask])
  return <FramedNoticeContent {...props} isFramed={isReady === true} />
}
