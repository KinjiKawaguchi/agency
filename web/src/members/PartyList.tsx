import type { ReactNode } from 'react'
import type { OrgParty } from '../api/clientApi'
import { useI18n } from '../i18n'
import '../i18n/areas/members'

interface Props {
  parties: readonly OrgParty[]
  labels: ReadonlyMap<string, string>
  empty: string
  /** Where a party is, said beside its name, given what its department alone would say. The department when absent. */
  placeOf?: (party: OrgParty, department: string | undefined) => ReactNode
  /** What can be done about a party, under what is said of it. */
  actionOf?: (party: OrgParty) => ReactNode
}

/** The seats no one has taken, or the external parties: where each is, what to ask it about and who answers for it. */
export function PartyList({ parties, labels, empty, placeOf, actionOf }: Props) {
  const { t } = useI18n()
  const text = t.members
  if (parties.length === 0) return <p className="muted">{empty}</p>
  return (
    <ul className="mb-list">
      {parties.map((party) => {
        const department = party.department === undefined ? undefined : text.department(party.department)
        const place = placeOf === undefined ? department : placeOf(party, department)
        return (
          <li key={party.id} className="mb-member">
            <p className="mb-name">
              <b>{party.label}</b>
              {place === undefined ? null : <span className="muted"> {place}</span>}
            </p>
            <p className="muted">{party.askAbout.length === 0 ? text.noTopics : text.askAbout(party.askAbout.join(', '))}</p>
            <p className="muted">{party.answeredBy.length === 0 ? text.ownerAnswers : text.answeredBy(party.answeredBy.map((id) => labels.get(id) ?? id).join(', '))}</p>
            {actionOf?.(party)}
          </li>
        )
      })}
    </ul>
  )
}
