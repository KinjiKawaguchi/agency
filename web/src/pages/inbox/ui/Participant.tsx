import type { ReactNode } from 'react'
import type { PersonKind } from '@/api/teamview'
import { initials } from '@/people/identity'
import { Face, type FaceSize } from '@/people/Face'
import './participant.css'

/** Whoever raised a request, as the list names them. */
export interface Who {
  name: string
  /** None for one that is not a person on the team, such as the board: its face has the initials and says neither agent nor human. */
  kind: PersonKind | undefined
}

/** The face alone. It is hidden from assistive technology, as the name stands beside it. */
export function WhoFace({ who, size }: { who: Who; size: FaceSize }) {
  if (who.kind !== undefined) return <Face label={who.name} kind={who.kind} size={size} />
  return (
    <span className={`participant-face size-${size}`} title={who.name} aria-hidden="true">
      {initials(who.name)}
    </span>
  )
}

/** The name, and the team after it. Each is given as it is drawn, so that the words searched can be marked in it. */
export const WhoName = ({ name, team }: { name: ReactNode; team: ReactNode }) => (
  <span className="participant-name">
    {name} <small>{team}</small>
  </span>
)
