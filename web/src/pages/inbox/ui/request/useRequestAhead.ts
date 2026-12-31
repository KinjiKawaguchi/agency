import { useEffect, useRef } from 'react'
import { whenIdle } from '@/shared/lib/loading'
import { deskDocument, openRequest } from './parts'

/** Fetches the files of an open request before one is drawn: at once where the page opens on one, and else once the list has been drawn, so that they are here when a row is pressed. */
export function useRequestAhead(isOneNamed: boolean): void {
  const isNeededNow = useRef(isOneNamed)
  useEffect(() => {
    // One that does not come is asked for again, and told, where the request is drawn.
    const fetchAhead = (): void => {
      void Promise.allSettled([deskDocument.load(), openRequest.load()])
    }
    if (!isNeededNow.current) return whenIdle(fetchAhead)
    fetchAhead()
    return undefined
  }, [])
}
