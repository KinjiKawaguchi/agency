import type { PersonState } from '@/api/teamview'
import { WhoFace } from '@/entities/participant'
import { useI18n } from '@/i18n'
import { Face } from '@/entities/person'
import { BrokenMark } from '../badges'
import { peopleUnder, type UnitTree } from '../../model/unitModel'
import '@/i18n/areas/orgUnits'

/** The node's count of requests still awaiting an answer in the indicated team or branch. */
export function WaitingMark({ count }: { count?: number | undefined }) {
  const { t, fmt } = useI18n()
  if (count === undefined || count === 0) return null
  const number = fmt.integer(count)
  return <span className="unit-waiting-count" role="img" aria-label={t.orgUnits.waiting(number)}>{number}</span>
}

/** How many faces a folded unit shows; the rest are a number. */
const FACES = 4

/**
 * The face of a row, with the mark of what an agent is doing at its corner. A state the team did not give, or does not know, has no mark (it is never drawn as idle),
 * and while the teams are being read a placeholder stands where the mark of an agent will.
 */
export function RowFace({ label, isAgent, state, isLoading }: { label: string; isAgent: boolean; state: PersonState | undefined; isLoading: boolean }) {
  return (
    <span className="unit-face">
      <WhoFace who={{ name: label, kind: isAgent ? 'agent' : 'human' }} size="sm" state={state === 'unknown' ? undefined : state} />
      {isAgent && isLoading && state === undefined ? <span className="unit-state-waiting" aria-hidden="true" /> : null}
    </span>
  )
}

/** What a unit's row says after its name: who is in it while it is folded, and that one of its rules is not kept. */
export function UnitMarks({ tree, unit, isFolded, isBroken }: { tree: UnitTree; unit: string; isFolded: boolean; isBroken: boolean }) {
  const { t } = useI18n()
  const people = isFolded ? peopleUnder(tree, unit) : []
  if (people.length === 0 && !isBroken) return null
  return (
    <span className="unit-marks">
      {people.length === 0 ? null : (
        <span className="unit-mates" title={t.orgUnits.mates(people.map((card) => card.member.label))}>
          {people.slice(0, FACES).map(({ key, member }) => (
            <Face key={key} label={member.label} kind={member.kind === 'agent' ? 'agent' : 'human'} size="xs" />
          ))}
          {people.length > FACES ? <small>+{people.length - FACES}</small> : null}
        </span>
      )}
      {isBroken ? <BrokenMark /> : null}
    </span>
  )
}
