import { useEffect, useMemo, useState, type ReactNode } from 'react'
import { IconButton } from '../../icons/IconButton'
import type { Me } from '../../api/clientApi'
import type { UnreadTeam } from '../../api/queries'
import { failureText } from '../../api/failure'
import { useI18n } from '../../i18n'
import { rootChangesOf } from '../../rootchange/changes'
import { describeChange } from '../../rootchange/describe'
import { useHeldNames } from '../../rootchange/useHeldNames'
import { Loading, Skeleton } from '../../shared/Skeleton'
import type { DeskItem } from '../items'
import { RecentDecisions } from '../RecentDecisions'
import { filterCount, isNarrowed, matchesRequest, matchesSign, needleOf, NO_CONDITIONS, sortedEntries, type Conditions } from './conditions'
import { requestEntryOf, signEntryOf, type RequestEntry } from './entries'
import { GroupHead } from './GroupHead'
import { RequestCard, SignCard } from './InboxCard'
import { InboxTop } from './InboxTop'
import { InboxSkeleton } from './InboxSkeleton'
import { LIST_KINDS, type ListKind } from './kinds'
import { unreadOf, useSeen } from './seen'
import { UnreadTeams } from './UnreadTeams'
import './inbox.css'

interface InboxListProps {
  me: Me
  /** Every open request of the teams read so far, the viewer's and the others'. */
  items: readonly DeskItem[]
  selected: string | undefined
  onSelect: (key: string) => void
  /** What narrows the inbox, kept by the page so that the open request can narrow it too (its team's tag). */
  conditions: Conditions
  onConditionsChange: (next: Conditions) => void
  /** The keys of the requests as the list shows them (the ones the viewer is asked for, in their open groups), for the keys that move through it. */
  onOrder: (keys: readonly string[]) => void
  /** Some team has not answered yet: what is told of them all is not known. */
  isLoading: boolean
  /** No request could be read: the list says so in place of itself. */
  error: Error | null
  /** The teams that could not be read while others were: each is said by its name, and what is counted is of the others only. */
  unreadTeams: readonly UnreadTeam[]
  onRetry: () => void
  /** The team the page was opened for (a link from the overview): shown as a chip of the band that takes it away. */
  scope?: { label: string; onDrop: () => void } | undefined
  /** Whether the list is folded to a column of numbers beside the open request, and the way to fold or unfold it; none on a phone, where the list is a screen of its own. */
  fold?: { isFolded: boolean; onFold: (isFolded: boolean) => void } | undefined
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

/** The list folded: each request (and each change to sign) as its number in the list, the open one marked, with its title as its name. */
function FoldedList({ entries, selected, onSelect, onUnfold }: { entries: ReadonlyArray<{ key: string; title: string; isUnread: boolean }>; selected: string | undefined; onSelect: (key: string) => void; onUnfold: () => void }) {
  const { t } = useI18n()
  const text = t.desk.inbox
  return (
    <section className="inbox is-folded" aria-labelledby="inbox-title">
      <header className="inbox-head">
        <h1 id="inbox-title" className="sr-only">
          {text.title}
        </h1>
        <IconButton icon="open" label={text.sidebar.show} aria-expanded={false} onClick={onUnfold} />
      </header>
      <ol className="inbox-numbers">
        {entries.map((entry, index) => (
          <li key={entry.key}>
            <button type="button" className="inbox-number" aria-current={entry.key === selected ? 'true' : undefined} aria-label={entry.title} title={entry.title} onClick={() => onSelect(entry.key)}>
              {index + 1}
              {entry.isUnread ? <span className="inbox-new-dot" aria-hidden="true" /> : null}
            </button>
          </li>
        ))}
      </ol>
    </section>
  )
}

export function InboxList({ me, items, selected, onSelect, conditions, onConditionsChange: setConditions, onOrder, isLoading, error, unreadTeams, onRetry, scope, fold }: InboxListProps) {
  const { t } = useI18n()
  const text = t.desk.inbox
  const [isNarrowing, setIsNarrowing] = useState(false)
  const [folded, setFolded] = useState<Readonly<Partial<Record<FoldKey, boolean>>>>({})
  const isManyOrgs = me.orgs.length > 1
  const requests = useMemo(() => items.map((item) => requestEntryOf(me, item)), [me, items])
  const signs = useMemo(() => rootChangesOf(me).map((change) => signEntryOf(me, change)), [me])
  const names = useHeldNames(signs.map((entry) => entry.change))
  const seen = useSeen(requests, selected, !isLoading)
  const needle = needleOf(conditions.query)
  const visible = sortedEntries(requests.filter((entry) => matchesRequest(entry, conditions)), conditions.sort)
  const visibleSigns = signs.filter((entry) => matchesSign(entry, describeChange(entry.change, t.desk.rootChanges, names), conditions))
  const shownCount = visible.filter((entry) => entry.isMine).length + visibleSigns.length
  const mine = requests.filter((entry) => entry.isMine)
  const allCount = mine.length + signs.length
  const froms = [...new Set(requests.map((entry) => entry.raisedBy))]
  const isFolded = (key: FoldKey): boolean => folded[key] === true && needle === ''
  const toggle = (key: FoldKey) => () => setFolded((now) => ({ ...now, [key]: now[key] !== true }))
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
              <SignCard key={entry.key} entry={entry} isSelected={entry.key === selected} query={conditions.query} isManyOrgs={isManyOrgs} onSelect={() => onSelect(entry.key)} />
            ))}
          </ul>
        ) : cards(list, text.kinds[kind])}
      </section>
    )
  }
  const others = visible.filter((entry) => !entry.isMine)
  const orderKeys = (['decision', 'question'] as const).flatMap((kind) => (isFolded(kind) ? [] : visible.filter((entry) => entry.isMine && entry.kind === kind).map((entry) => entry.key)))
  const orderId = orderKeys.join('\u0000')
  // The keys are told when the order changes, which `orderId` (their joined text) says; `onOrder` is a state setter and `orderKeys` is made anew at each draw.
  useEffect(() => onOrder(orderKeys), [orderId])
  // What turns the search on is said in its name, as the filter's is: how many conditions narrow the list, the kind and the words with them.
  const narrowedBy = filterCount(conditions) + (scope === undefined ? 0 : 1) + (needle === '' ? 0 : 1) + (conditions.kind === 'all' ? 0 : 1)
  if (fold?.isFolded === true) {
    const numbered = [
      ...(['decision', 'question'] as const).flatMap((kind) => visible.filter((entry) => entry.isMine && entry.kind === kind).map((entry) => ({ key: entry.key, title: entry.item.request.title, isUnread: unreadOf(entry, seen) > 0 }))),
      ...visibleSigns.map((entry) => ({ key: entry.key, title: describeChange(entry.change, t.desk.rootChanges, names), isUnread: false })),
      ...others.map((entry) => ({ key: entry.key, title: entry.item.request.title, isUnread: unreadOf(entry, seen) > 0 })),
    ]
    return <FoldedList entries={numbered} selected={selected} onSelect={onSelect} onUnfold={() => fold.onFold(false)} />
  }
  return (
    <section className="inbox" aria-labelledby="inbox-title">
      <header className="inbox-head">
        <h1 id="inbox-title">{text.title}</h1>
        <IconButton icon="search" label={narrowedBy === 0 ? text.sidebar.narrow : text.filters.withCount(text.sidebar.narrow, narrowedBy)} aria-expanded={isNarrowing} className={isNarrowing || narrowedBy > 0 ? 'is-on' : undefined} onClick={() => setIsNarrowing((now) => !now)} />
        {fold === undefined ? null : <IconButton icon="dock" label={text.sidebar.hide} aria-expanded onClick={() => fold.onFold(true)} />}
      </header>
      <InboxTop me={me} froms={froms} conditions={conditions} onChange={setConditions} shownCount={shownCount} allCount={error === null && unreadTeams.length === 0 ? allCount : undefined} scope={scope} isOpen={isNarrowing} />
      {/* When no team was read, the list's own failure says it once; otherwise each team that could not be read is said by its name. */}
      {error === null ? (
        <UnreadTeams teams={unreadTeams} isManyOrgs={me.orgs.length > 1} orgLabel={(org) => me.orgs.find((one) => one.id === org)?.label ?? org} />
      ) : (
        <InboxFailed error={error} onRetry={onRetry} />
      )}
      {LIST_KINDS.map(group)}
      {shownCount === 0 && !isLoading && error === null ? (
        isNarrowed(conditions) ? (
          <NothingHere title={text.noMatch.title} text={text.noMatch.text}>
            <button type="button" className="btn" onClick={() => setConditions(NO_CONDITIONS)}>
              {text.noMatch.clear}
            </button>
          </NothingHere>
        ) : unreadTeams.length > 0 ? null : (
          // Nothing waits only when every team was read: a team that could not be read is said above, and may hold requests.
          <NothingHere title={text.empty.title} text={text.empty.text} />
        )
      ) : null}
      {isLoading && requests.length > 0 ? (
        <Loading quiet>
          <Skeleton kind="box" />
        </Loading>
      ) : null}
      <RecentDecisions me={me} conditions={conditions} isFolded={folded.recent === true} onToggle={toggle('recent')} selected={selected} onOpen={onSelect} />
      {others.length === 0 ? null : (
        <section>
          <GroupHead label={text.others} count={others.length} isFolded={isFolded('others')} onToggle={toggle('others')} />
          {isFolded('others') ? null : cards(others, text.others)}
        </section>
      )}
    </section>
  )
}
