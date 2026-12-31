import { useEffect, type ComponentType } from 'react'
import { POLL_MS } from '../api/queries'
import { onDemand, useOnDemand, type OnDemand } from '../shared/lib/loading'

/** What says the notices, with its words: it draws nothing, so the first screen does not wait for it. */
const notices = onDemand<ComponentType>(async () => (await import('./Notices')).Notices)

/**
 * The notices, whose files are asked for as the frame is drawn. Where they do not come, nothing on the page would show that notices are missing, so they are asked for again, as often as
 * the node is read, until they are here. What is news is told from the first reading after that.
 */
export function LateNotices({ source = notices }: { source?: OnDemand<ComponentType> }) {
  const { part: Notices, ask } = useOnDemand(source)
  const isHere = Notices !== undefined
  useEffect(() => {
    if (isHere) return undefined
    ask()
    const again = setInterval(ask, POLL_MS)
    return () => clearInterval(again)
  }, [ask, isHere])
  return Notices === undefined ? null : <Notices />
}
