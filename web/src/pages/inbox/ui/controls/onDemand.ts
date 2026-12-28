import { startTransition, useCallback, useRef, useState } from 'react'
import { loadOnce } from '@/shared/lib/lazyPage'

/** A part of the page whose files come only when they are asked for. */
export interface OnDemand<Part> {
  /** The part, once its files are here. */
  now: () => Part | undefined
  /** Asks for the files, once however many ask. After a load that failed the next one asks again. */
  load: () => Promise<unknown>
}

export function onDemand<Part>(fetchPart: () => Promise<Part>): OnDemand<Part> {
  let here: Part | undefined
  return {
    now: () => here,
    load: loadOnce(async () => {
      here = await fetchPart()
    }),
  }
}

interface Standing<Part> {
  part: Part | undefined
  /** How many loads in a row failed; none while one is on its way. */
  failures: number
}

/**
 * A part and how its files stand. One whose files are here is there from the first draw; one that arrives later is drawn in a transition, so that it holds up nothing that is being done.
 * `ask` asks for the files, and `warm` does so ahead of time, where a failure is not told.
 */
export function useOnDemand<Part>(source: OnDemand<Part>) {
  const [standing, setStanding] = useState<Standing<Part>>(() => ({ part: source.now(), failures: 0 }))
  const isAsking = useRef(false)
  const failed = useRef(0)
  const ask = useCallback((): void => {
    const part = source.now()
    setStanding((now) => (now.part === part && now.failures === 0 ? now : { part, failures: 0 }))
    if (part !== undefined || isAsking.current) return
    isAsking.current = true
    void source
      .load()
      .then(
        () => startTransition(() => setStanding({ part: source.now(), failures: 0 })),
        () => {
          failed.current += 1
          setStanding({ part: undefined, failures: failed.current })
        },
      )
      .finally(() => {
        isAsking.current = false
      })
  }, [source])
  const warm = useCallback((): void => void source.load().catch(() => undefined), [source])
  return { ...standing, ask, warm }
}
