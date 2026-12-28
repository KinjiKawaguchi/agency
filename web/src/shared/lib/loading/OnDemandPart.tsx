import { useEffect, type ReactNode } from 'react'
import { LoadFailed } from './LoadFailed'
import { useOnDemand, type OnDemand } from './onDemand'

interface OnDemandPartProps<Part> {
  source: OnDemand<Part>
  /** The shape of the part, which stands where it will be while its files come. */
  shape: ReactNode
  /** What holds the shape, or the word that the files did not come: the way back over a screen, say. The part draws its own. */
  around?: (standing: ReactNode) => ReactNode
  children: (part: Part) => ReactNode
}

/**
 * A part of a screen that is asked for when it is first drawn. It takes a `key` where another source may be drawn in the same place, since what it has
 * loaded is kept as long as it stands.
 */
export function OnDemandPart<Part>({ source, shape, around = (standing) => standing, children }: OnDemandPartProps<Part>) {
  const { part, failures, ask } = useOnDemand(source)
  useEffect(() => ask(), [ask])
  if (part !== undefined) return children(part)
  return around(failures > 0 ? <LoadFailed isPart failures={failures} onTryAgain={ask} waiting={shape} /> : shape)
}
