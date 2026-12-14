import { useState } from 'react'
import type { Me } from '../../api/clientApi'
import { useI18n } from '../../i18n'
import { Icon } from '../../icons/Icon'
import { IconButton } from '../../icons/IconButton'
import { filterCount, needleOf, NO_CONDITIONS, type Conditions } from './conditions'
import { InboxFilters } from './InboxFilters'
import { LIST_KINDS } from './kinds'

interface InboxTopProps {
  me: Me
  /** Whoever raised the requests that were read, for the people to choose among. */
  froms: readonly string[]
  conditions: Conditions
  onChange: (next: Conditions) => void
  /** How many requests meet the conditions, and how many there are in all (not known while some team could not be read). */
  shownCount: number
  allCount: number | undefined
  /** The team the page is narrowed to by its address: a condition like the others, which takes itself away. */
  scope?: { label: string; onDrop: () => void } | undefined
  /** Whether the search, the filters and the kinds are shown: they open from the list's heading. The conditions in force are shown either way, each with the way to take it off. */
  isOpen: boolean
}

/** What narrows the inbox: the search, the panel of filters, the conditions that stand as chips that remove themselves, and the kinds. */
export function InboxTop({ me, froms, conditions, onChange, shownCount, allCount, scope, isOpen }: InboxTopProps) {
  const { t } = useI18n()
  const text = t.desk.inbox
  const [isFilterOpen, setIsFilterOpen] = useState(false)
  const needle = needleOf(conditions.query)
  const placeLabel = (key: string): string => {
    const [org, team] = key.split('/')
    const orgRef = me.orgs.find((one) => one.id === org)
    const teamLabel = orgRef?.teams.find((one) => one.id === team)?.label ?? team
    return team === undefined ? (orgRef?.label ?? key) : me.orgs.length > 1 ? `${orgRef?.label ?? org} / ${teamLabel}` : (teamLabel ?? key)
  }
  // What turns the filter on is also said in its name, since a colour alone is not read: the word of the icon and how many conditions narrow the list.
  const narrowedBy = filterCount(conditions) + (scope === undefined ? 0 : 1)
  const dropChips = [
    ...(scope === undefined ? [] : [{ id: 'scope', label: scope.label, drop: scope.onDrop }]),
    ...(needle === '' ? [] : [{ id: 'query', label: text.applied.query(conditions.query.trim()), drop: () => onChange({ ...conditions, query: '' }) }]),
    ...conditions.places.map((key) => ({ id: `place:${key}`, label: placeLabel(key), drop: () => onChange({ ...conditions, places: conditions.places.filter((one) => one !== key) }) })),
    ...conditions.froms.map((from) => ({ id: `from:${from}`, label: from, drop: () => onChange({ ...conditions, froms: conditions.froms.filter((one) => one !== from) }) })),
    ...(conditions.sort === 'recent' ? [] : [{ id: 'sort', label: text.filters.sortWaiting, drop: () => onChange({ ...conditions, sort: 'recent' }) }]),
    // With the kinds' tabs closed, a kind in force is said as a condition like the others.
    ...(isOpen || conditions.kind === 'all' ? [] : [{ id: 'kind', label: text.kinds[conditions.kind], drop: () => onChange({ ...conditions, kind: 'all' }) }]),
  ]
  return (
    <div className="inbox-top">
      {isOpen ? (
      <div className="inbox-search">
        <input type="search" value={conditions.query} placeholder={text.search} aria-label={text.search} autoComplete="off" onChange={(event) => onChange({ ...conditions, query: event.target.value })} />
        <IconButton
          icon="filter"
          label={narrowedBy === 0 ? undefined : text.filters.withCount(t.icons.words.filter, narrowedBy)}
          aria-expanded={isFilterOpen}
          className={narrowedBy > 0 ? 'is-on' : undefined}
          onClick={() => setIsFilterOpen((open) => !open)} />
      </div>
      ) : null}
      {isOpen && isFilterOpen ? <InboxFilters me={me} froms={froms} conditions={conditions} onChange={onChange} /> : null}
      {dropChips.length === 0 ? null : (
        <div className="inbox-applied" role="group" aria-label={text.applied.label}>
          {dropChips.map((chip) => (
            <button key={chip.id} type="button" className="inbox-achip" aria-label={text.applied.drop(chip.label)} onClick={chip.drop}>
              <span>{chip.label}</span>
              <Icon name="close" />
            </button>
          ))}
          {dropChips.length > 1 ? (
            <button
              type="button"
              className="btn quiet"
              onClick={() => {
                onChange(NO_CONDITIONS)
                scope?.onDrop()
              }}
            >
              {text.applied.clear}
            </button>
          ) : null}
          {/* With nothing to show, the list below says so in its heading: the line stays a status for a screen reader and is not drawn twice. */}
          <span className={shownCount === 0 ? 'inbox-results sr-only' : 'inbox-results'} role="status">
            {shownCount === 0 ? text.applied.none : allCount === undefined ? text.applied.matching(shownCount) : text.applied.results(shownCount, allCount)}
          </span>
        </div>
      )}
      {isOpen ? (
      <div className="inbox-kinds" role="group" aria-label={text.kindsLabel}>
        {(['all', ...LIST_KINDS] as const).map((kind) => (
          <button type="button" key={kind} aria-pressed={conditions.kind === kind} onClick={() => onChange({ ...conditions, kind })}>
            {text.kinds[kind]}
          </button>
        ))}
      </div>
      ) : null}
    </div>
  )
}
