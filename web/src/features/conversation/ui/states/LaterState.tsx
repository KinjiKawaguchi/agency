import type { ReactNode } from 'react'
import { onDemand, OnDemandPart } from '@/shared/lib/loading'

type States = typeof import('./chatParts')

// What a chat shows now and then, out of the chat's own files, which have little room. It is asked for as soon as they are, beside the read of the conversation.
const states = onDemand((): Promise<States> => import('./chatParts'))
// A load that fails here is asked again, and told of, where a part is first drawn.
void states.load().catch(() => undefined)

export function LaterState({ children }: { children: (part: States) => ReactNode }) {
  return (
    <OnDemandPart source={states} shape={null}>
      {children}
    </OnDemandPart>
  )
}
