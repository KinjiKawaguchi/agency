import type { Me } from '../../api/clientApi'
import { useI18n } from '../../i18n'
import type { Conditions, Sort } from './conditions'

const toggled = (list: readonly string[], value: string): string[] => (list.includes(value) ? list.filter((one) => one !== value) : [...list, value])

/** The panel of what narrows the inbox: places and people (any number of each), and the order. */
export function InboxFilters({ me, froms, conditions, onChange }: { me: Me; froms: readonly string[]; conditions: Conditions; onChange: (next: Conditions) => void }) {
  const { t } = useI18n()
  const text = t.desk.inbox.filters
  const isManyOrgs = me.orgs.length > 1
  return (
    <div className="inbox-filters">
      <div className="inbox-fgroup" role="group" aria-label={text.places}>
        <span className="inbox-flabel">{text.places}</span>
        {me.orgs.map((org) => (
          <div className="inbox-forg" key={org.id}>
            {isManyOrgs ? (
              <button type="button" className="inbox-tchip is-org" aria-pressed={conditions.places.includes(org.id)} onClick={() => onChange({ ...conditions, places: toggled(conditions.places, org.id) })}>
                {text.orgAll(org.label)}
              </button>
            ) : null}
            {org.teams.map((team) => (
              <button type="button" className="inbox-tchip" key={team.id} aria-pressed={conditions.places.includes(`${org.id}/${team.id}`)} onClick={() => onChange({ ...conditions, places: toggled(conditions.places, `${org.id}/${team.id}`) })}>
                {team.label}
              </button>
            ))}
          </div>
        ))}
      </div>
      {froms.length === 0 ? null : (
        <div className="inbox-fgroup" role="group" aria-label={text.froms}>
          <span className="inbox-flabel">{text.froms}</span>
          <div className="inbox-forg">
            {froms.map((from) => (
              <button type="button" className="inbox-tchip" key={from} aria-pressed={conditions.froms.includes(from)} onClick={() => onChange({ ...conditions, froms: toggled(conditions.froms, from) })}>
                {from}
              </button>
            ))}
          </div>
        </div>
      )}
      <label className="inbox-fgroup">
        <span className="inbox-flabel">{text.sort}</span>
        <select value={conditions.sort} onChange={(event) => onChange({ ...conditions, sort: event.target.value === 'waiting' ? 'waiting' : ('recent' satisfies Sort) })}>
          <option value="recent">{text.sortRecent}</option>
          <option value="waiting">{text.sortWaiting}</option>
        </select>
      </label>
    </div>
  )
}
