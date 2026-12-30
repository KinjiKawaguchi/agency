import { useEffect } from 'react'
import { onDemand, useOnDemand } from '../lib/loading'
import { FramedNoticeContent, type FramedNoticeProps } from './framed-notice-content'

// The frame module owns the lazy stylesheet. Its readiness decorates the mounted notice.
const frame = onDemand(async () => (await import('./framed-notice')).FramedNotice)

/** Existing words and controls stay available even if the notice's files cannot be loaded. */
export function DeferredFramedNotice(props: FramedNoticeProps) {
  const { part: loadedFrame, ask } = useOnDemand(frame)
  useEffect(() => ask(), [ask])
  return <FramedNoticeContent {...props} isFramed={loadedFrame !== undefined} />
}
