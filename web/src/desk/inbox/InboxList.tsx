import { useMemo, useState, type ReactNode } from 'react'
import type { Me } from '../../api/clientApi'
import { failureText } from '../../api/failure'
import { useI18n } from '../../i18n'
import { rootChangesOf } from '../../rootchange/changes'
import { describeChange } from '../../rootchange/describe'
import { Loading, Skeleton } from '../../shared/Skeleton'
import type { DeskItem } from '../items'
import { RecentDecisions } from '../RecentDecisions'
import { filterCount, isNarrowed, matchesRequest, matchesSign, needleOf, NO_CONDITIONS, sortedEntries, type Conditions } from './conditions'
import { requestEntryOf, signEntryOf, type RequestEntry } from './entries'
import { GroupHead } from './GroupHead'
import { RequestCard, SignCard } from './InboxCard'
import { InboxFilters } from './InboxFilters'
import { InboxSkeleton } from './InboxSkeleton'
import { LIST_KINDS, type ListKind } from './kinds'
import { unreadOf, useSeen } from './seen'
import { Summary } from './Summary'
import './inbox.css'

interface InboxListProps {
  me: Me
  /** Every open request of the teams read so far, the viewer's and the others'. */
  items: readonly DeskItem[]
  selected: string | undefined
  onSelect: (key: string) => void
  /** Some team has not answered yet: what is told of them all is not known. */
  isLoading: boolean
  error: Error | null
  onRetry: () => void
}

type FoldKey = ListKind | 'recent' | 'others'

function NothingHere({ title, text, children }: { title: string; text: string; children?: ReactNode }) {
  return (
    <div className="inbox-nothing">
      <span className="inbox-nothing-icon" aria-hidden="true">
        <svg viewBox="0 0 24 24">
          <path d="M4 13l2.2-7h11.6L20 13v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1z" />
          <path d="M4 13h4.5l1 2.5h5l1-2.5H20" />
          <path d="M9.5 9.5l2 2 3.5-3.5" />
        </svg>
      </span>
      <strong>{title}</strong>
      <span>{text}</span>
      {children}
    </div>
  )
}

/** The requests could not be read: said, and offered again. */
export function InboxFailed({ error, onRetry }: { error: Error; onRetry: () => void }) {
  const { t } = useI18n()
  return (
    <div className="inbox-failed" role="alert">
      <strong>{t.desk.inbox.failed.title}</strong>
      <span>{failureText(t, error)}</span>
      <button type="button" className="btn" onClick={onRetry}>
        {t.desk.inbox.failed.retry}
      </button>
    </div>
  )
}

/** Before the viewer is known there is nothing of the inbox to draw but its shape; if the viewer cannot be read, that is said instead. */
export function InboxUnread({ error, onRetry }: { error: Error | null; onRetry: () => void }) {
  return error === null ? <InboxSkeleton /> : <InboxFailed error={error} onRetry={onRetry} />
}

export function InboxList({ me, items, selected, onSelect, isLoading, error, onRetry }: InboxListProps) {
  const { t } = useI18n()
  const text = t.desk.inbox
  const [conditions, setConditions] = useState<Conditions>(NO_CONDITIONS)
  const [isFilterOpen, setIsFilterOpen] = useState(false)
  const [folded, setFolded] = useState<Readonly<Partial<Record<FoldKey, boolean>>>>({})
  const isManyOrgs = me.orgs.length > 1
  const requests = useMemo(() => items.map((item) => requestEntryOf(me, item)), [me, items])
  const signs = useMemo(() => rootChangesOf(me).map((change) => signEntryOf(me, change)), [me])
  const seen = useSeen(requests, selected, !isLoading)
  const needle = needleOf(conditions.query)
  const visible = sortedEntries(requests.filter((entry) => matchesRequest(entry, conditions)), conditions.sort)
  const visibleSigns = signs.filter((entry) => matchesSign(entry, describeChange(entry.change, t.desk.rootChanges), conditions))
  const shownCount = visible.filter((entry) => entry.isMine).length + visibleSigns.length
  const mine = requests.filter((entry) => entry.isMine)
  const allCount = mine.length + signs.length
  const froms = [...new Set(requests.map((entry) => entry.raisedBy))]
  const isFolded = (key: FoldKey): boolean => folded[key] === true && needle === ''
  const toggle = (key: FoldKey) => () => setFolded((now) => ({ ...now, [key]: now[key] !== true }))
  const placeLabel = (key: string): string => {
    const [org, team] = key.split('/')
    const orgRef = me.orgs.find((one) => one.id === org)
    const teamLabel = orgRef?.teams.find((one) => one.id === team)?.label ?? team
    return team === undefined ? (orgRef?.label ?? key) : isManyOrgs ? `${orgRef?.label ?? org} / ${teamLabel}` : (teamLabel ?? key)
  }
  const dropChips = [
    ...(needle === '' ? [] : [{ id: 'query', label: text.applied.query(conditions.query.trim()), drop: () => setConditions({ ...conditions, query: '' }) }]),
    ...conditions.places.map((key) => ({ id: `place:${key}`, label: placeLabel(key), drop: () => setConditions({ ...conditions, places: conditions.places.filter((one) => one !== key) }) })),
    ...conditions.froms.map((from) => ({ id: `from:${from}`, label: from, drop: () => setConditions({ ...conditions, froms: conditions.froms.filter((one) => one !== from) }) })),
    ...(conditions.sort === 'recent' ? [] : [{ id: 'sort', label: text.filters.sortWaiting, drop: () => setConditions({ ...conditions, sort: 'recent' }) }]),
  ]
  const cards = (list: readonly RequestEntry[], label: string) => (
    <div role="listbox" aria-label={label}>
      {list.map((entry) => (
        <RequestCard key={entry.key} entry={entry} isSelected={entry.key === selected} isManyOrgs={isManyOrgs} query={conditions.query} unread={unreadOf(entry, seen)} onSelect={() => onSelect(entry.key)} />
      ))}
    </div>
  )
  const group = (kind: ListKind) => {
    const list = kind === 'sign' ? [] : visible.filter((entry) => entry.isMine && entry.kind === kind)
    const count = kind === 'sign' ? visibleSigns.length : list.length
    if (count === 0) return null
    return (
      <section key={kind}>
        <GroupHead label={text.kinds[kind]} count={count} isFolded={isFolded(kind)} onToggle={toggle(kind)} />
        {isFolded(kind) ? null : kind === 'sign' ? (
          <ul className="inbox-signs">
            {visibleSigns.map((entry) => (
              <SignCard key={entry.key} entry={entry} query={conditions.query} isManyOrgs={isManyOrgs} />
            ))}
          </ul>
        ) : cards(list, text.kinds[kind])}
      </section>
    )
  }
  const others = visible.filter((entry) => !entry.isMine)
  return (
    <section className="inbox" aria-labelledby="inbox-title">
      <header className="inbox-head">
        <h1 id="inbox-title">{text.title}</h1>
        {allCount === 0 && !isLoading ? null : <Summary requests={isLoading ? null : allCount} waiting={isLoading ? null : mine.reduce((sum, entry) => sum + entry.waiting, 0)} />}
      </header>
      <div className="inbox-top">
        <div className="inbox-search">
          <input type="search" value={conditions.query} placeholder={text.search} aria-label={text.search} autoComplete="off" onChange={(event) => setConditions({ ...conditions, query: event.target.value })} />
          <button type="button" className="btn" aria-expanded={isFilterOpen} onClick={() => setIsFilterOpen((open) => !open)}>
            {text.filter}
            {filterCount(conditions) > 0 ? <span className="inbox-badge">{filterCount(conditions)}</span> : null}
          </button>
        </div>
        {isFilterOpen ? <InboxFilters me={me} froms={froms} conditions={conditions} onChange={setConditions} /> : null}
        {dropChips.length === 0 ? null : (
          <div className="inbox-applied" role="group" aria-label={text.applied.label}>
            {dropChips.map((chip) => (
              <button key={chip.id} type="button" className="inbox-achip" aria-label={text.applied.drop(chip.label)} onClick={chip.drop}>
                <span>{chip.label}</span>
                <span aria-hidden="true">×</span>
              </button>
            ))}
            {dropChips.length > 1 ? (
              <button type="button" className="btn quiet" onClick={() => setConditions(NO_CONDITIONS)}>
                {text.applied.clear}
              </button>
            ) : null}
            <span className="inbox-results" role="status">
              {shownCount === 0 ? text.applied.none : text.applied.results(shownCount, allCount)}
            </span>
          </div>
        )}
        <div className="inbox-kinds" role="group" aria-label={text.kindsLabel}>
          {(['all', ...LIST_KINDS] as const).map((kind) => (
            <button type="button" key={kind} aria-pressed={conditions.kind === kind} onClick={() => setConditions({ ...conditions, kind })}>
              {text.kinds[kind]}
            </button>
          ))}
        </div>
      </div>
      {error === null ? null : <InboxFailed error={error} onRetry={onRetry} />}
      {LIST_KINDS.map(group)}
      {shownCount === 0 && !isLoading && error === null ? (
        isNarrowed(conditions) ? (
          <NothingHere title={text.noMatch.title} text={text.noMatch.text}>
            <button type="button" className="btn" onClick={() => setConditions(NO_CONDITIONS)}>
              {text.noMatch.clear}
            </button>
          </NothingHere>
        ) : (
          <NothingHere title={text.empty.title} text={text.empty.text} />
        )
      ) : null}
      {isLoading && requests.length > 0 ? (
        <Loading quiet>
          <Skeleton kind="box" />
        </Loading>
      ) : null}
      <RecentDecisions me={me} conditions={conditions} isFolded={folded.recent === true} onToggle={toggle('recent')} />
      {others.length === 0 ? null : (
        <section>
          <GroupHead label={text.others} count={others.length} isFolded={isFolded('others')} onToggle={toggle('others')} />
          {isFolded('others') ? null : cards(others, text.others)}
        </section>
      )}
    </section>
  )
}
