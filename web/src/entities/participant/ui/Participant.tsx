import type { ReactNode } from 'react'
import type { PersonKind } from '@/api/teamview'
import type { StateKind } from '@/icons/registry'
import { StateMark } from '@/icons/StateMark'
import { initials } from '@/people/identity'
import { Face, type FaceSize } from '@/people/Face'
import './participant.css'

/** An agent or a person, as a list names them. */
export interface Who {
  name: string
  /** None for one that is not a person on the team, such as the board: its face has the initials and says neither agent nor human. */
  kind: PersonKind | undefined
}

interface WhoFaceProps {
  who: Who
  size: FaceSize
  /** What they are doing, where the node says so: a mark at the corner of the face. With none given the face has no mark, never the one for idle. */
  state?: StateKind | undefined
  /** The id of the mark, for what takes it as its description. */
  markId?: string
}

/** The face alone. It is hidden from assistive technology, as the name stands beside it; the mark of the state says its word. */
export function WhoFace({ who, size, state, markId }: WhoFaceProps) {
  const face =
    who.kind !== undefined ? (
      <Face label={who.name} kind={who.kind} size={size} />
    ) : (
      <span className={`participant-face size-${size}`} title={who.name} aria-hidden="true">
        {initials(who.name)}
      </span>
    )
  if (state === undefined) return face
  return (
    <span className={`participant-stated${state === 'away' ? ' is-away' : ''}`}>
      {face}
      <span id={markId} className="participant-state">
        <StateMark kind={state} />
      </span>
    </span>
  )
}

/** The name, and the team after it. Each is given as it is drawn, so that the words searched can be marked in it. */
export const WhoName = ({ name, team }: { name: ReactNode; team: ReactNode }) => (
  <span className="participant-name">
    {name} <small>{team}</small>
  </span>
)
