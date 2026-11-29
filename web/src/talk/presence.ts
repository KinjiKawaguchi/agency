import type { PersonState } from '../api/teamview'
import type { Presence } from '../people/state'

/** The ring of an agent's face for the state its team's runtime gives; none for a state it does not give (never drawn as idle). */
export function presenceOf(state: PersonState | undefined): Presence | undefined {
  return state === 'working' || state === 'idle' || state === 'away' ? state : undefined
}
