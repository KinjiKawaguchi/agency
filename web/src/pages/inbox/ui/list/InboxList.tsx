import '@/i18n/areas/inboxPage'
import { useEffect, useMemo, useState } from 'react'
import { Icon } from '@/icons/Icon'
import { IconButton } from '@/icons/IconButton'
import type { Me } from '@/api/clientApi'
import type { UnreadTeam } from '@/teams/useTeams'
import { failureText } from '@/api/failure'
import { useI18n } from '@/i18n'
import { rootChangesOf } from '@/rootchange/changes'
import { useHeldNames } from '@/rootchange/useHeldNames'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { LoadNotice, LoadFailed, onDemand, useOnDemand, whenIdle } from '@/shared/lib/loading'
import { isWaiting, type DeskItem } from '@/entities/request'
import { PlainButton } from '@/shared/ui/plain-button'
import { RecentDecisions } from './RecentDecisions'
import { isNarrowed, matchesRequest, needleOf, NO_CONDITIONS, sortedEntries, type Conditions } from '../../model/conditions'
import { controls } from './controls/controls'
import { requestEntryOf, signEntryOf, type RequestEntry, type SignEntry } from '../../model/entries'
import { GroupBody, GroupHead } from './GroupHead'
import { RequestCard, SignCard } from './InboxCard'
import { InboxTop } from './InboxTop'
import { InboxSkeleton, NarrowShape } from '../InboxSkeleton'
import { raisersOf } from './narrow/people'
import type { RunPlace } from '../run/RunPlace'
import { isToAnswer } from '../../model/toAnswer'
import { unreadOf, useSeen } from './seen'
import { TeamsUnread, type TroubledTeam } from '@/shared/TeamsUnread'
import { useSaysHere } from '@/shared/saidByPage'
import '@/shared/ui/theme.css'
import './list.css'
import './nothing.css'
import { groups } from './groups'

type InboxEntry = RequestEntry | (SignEntry & { title: string })

/** The wording of root changes is only needed when one waits for a signature. */
export const signWords = onDemand(() => import('./signatureRows'))

interface InboxListProps {
  me: Me
  /** Every open request of the teams read so far, the viewer's and the others'. */
  items: readonly DeskItem[]
  selected: string | undefined
  onSelect: (key: string) => void
  /** What narrows the inbox, kept by the page so that the open request can narrow it too (its team's tag). */
  conditions: Conditions
  onConditionsChange: (next: Conditions) => void
  /** The keys of what waits for the viewer, in the order the list shows it, for the keys that move through it. */
  onOrder: (keys: readonly string[]) => void
  /** Goes through the requests with these keys, in this order, one after another. */
  onStart: (run: { Place: typeof RunPlace; keys: readonly string[] }) => void
  /** Some team has not answered yet: what is told of them all is not known. */
  isLoading: boolean
  /** No request could be read: the list says so in place of itself. */
  error: Error | null
  /** The teams that could not be read while others were: each is said by its name, and what is counted is of the others only. */
  unreadTeams: readonly UnreadTeam[]
  /** The teams shown as a copy that could not be refreshed: said in the same line as those that could not be read. */
  copies: readonly TroubledTeam[]
  /** Whether the list is on the screen, not behind a request a phone has open. */
  isSeen: boolean
  onRetry: () => void
  /** Whether the list is folded to a column of numbers beside the open request, and the way to fold or unfold it; none on a phone, where the list is a screen of its own. */
  fold?: { isFolded: boolean; onFold: (isFolded: boolean) => void } | undefined
}

type FoldKey = 'handled' | 'others' | 'talk' | 'held'

/** Conditions narrow the list and nothing meets them: what to do about it, and the way to take them all off. */
function NothingMatches({ onClear }: { onClear: () => void }) {
  const text = useI18n().t.inboxPage.noMatch
  return (
    <div className="inbox-no-match">
      <span>{text.line}</span>
      <span className="sr-only">{text.text}</span>
      <IconButton icon="close" label={text.clear} onClick={onClear} />
    </div>
  )
}

/** Every team was read and nothing waits for the viewer: a calm picture and its words. */
function NothingWaits() {
  const { t } = useI18n()
  return (
    <div className="inbox-nothing is-done">
      <svg viewBox="0 0 48 48" aria-hidden="true" focusable="false">
        <circle cx="24" cy="24" r="18" />
        <path d="m16 24.5 5.5 5.5 11-11.5" />
      </svg>
      <p>{t.inboxPage.empty.line}</p>
    </div>
  )
}

/** The requests could not be read: said, and offered again. */
export function InboxFailed({ error, onRetry, isSeen = true }: { error: Error; onRetry: () => void; isSeen?: boolean }) {
  const { t } = useI18n()
  // A node that cannot be reached is said here, with the button to try again, and not a second time at the top of the pane.
  useSaysHere('node', isSeen)
  return (
    <LoadNotice className="inbox-failed" line={failureText(t, error)}>
      {/* What could not be read, for who does not see the list's place. */}
      <span className="sr-only">{t.inboxPage.failed.title}</span>
      <PlainButton look="outline" onClick={onRetry}>
        {t.inboxPage.failed.retry}
      </PlainButton>
    </LoadNotice>
  )
}

/** Before the viewer is known there is nothing of the inbox to draw but its shape; if the viewer cannot be read, that is said instead. */
export function InboxUnread({ error, onRetry, isNoneOpen }: { error: Error | null; onRetry: () => void; isNoneOpen: boolean }) {
  const { t } = useI18n()
  if (error === null) return <InboxSkeleton isNoneOpen={isNoneOpen} />
  return (
    <div className="inbox">
      <header className="inbox-head">
        <h1>
          <Icon name="inbox" />
          {t.inboxPage.title}
        </h1>
      </header>
      <InboxFailed error={error} onRetry={onRetry} />
    </div>
  )
}

/** The list folded: each request (and each change to sign) as its number in the list, the open one marked, with its title as its name. */
function FoldedList({ entries, selected, onSelect, onUnfold }: { entries: ReadonlyArray<{ key: string; title: string; isUnread: boolean }>; selected: string | undefined; onSelect: (key: string) => void; onUnfold: () => void }) {
  const { t } = useI18n()
  const text = t.inboxPage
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
            <PlainButton look="bare" className="inbox-number" aria-current={entry.key === selected ? 'true' : undefined} aria-label={entry.title} title={entry.title} onClick={() => onSelect(entry.key)}>
              {index + 1}
              {entry.isUnread ? <span className="inbox-new-dot" aria-hidden="true" /> : null}
            </PlainButton>
          </li>
        ))}
      </ol>
    </section>
  )
}

export function InboxList({ me, items, selected, onSelect, conditions, onConditionsChange: setConditions, onOrder, onStart, isLoading, error, unreadTeams, copies, isSeen, onRetry, fold }: InboxListProps) {
  const { t } = useI18n()
  const text = t.inboxPage
  const [folded, setFolded] = useState<Readonly<Partial<Record<FoldKey, boolean>>>>({ talk: true, held: true })
  const isManyOrgs = me.orgs.length > 1
  const inOrg = (one: TroubledTeam): TroubledTeam => (isManyOrgs ? { ...one, label: `${me.orgs.find((org) => org.id === one.org)?.label ?? one.org} / ${one.label}` } : one)
  const troubled = [...unreadTeams.map(({ org, team, label, failure }) => ({ org, team, label, error: failure.error })), ...copies].map(inOrg)
  // Nothing of a team's requests is known while it could not be read, or is a copy that was never read.
  const isSomeUnknown = unreadTeams.length > 0 || copies.some((one) => 'source' in one && one.source.fetchedAt === undefined)
  // The controls over the list are asked for once the list has been painted and the browser is idle, so that no request waits for them, or at once when a pointer or the focus comes to their place.
  const head = useOnDemand(controls)
  const { ask } = head
  const isHeadHeld = head.part === undefined && head.failures === 0
  useEffect(() => (isHeadHeld ? whenIdle(ask) : undefined), [isHeadHeld, ask])
  const atTheirPlace = isHeadHeld ? { onPointerEnter: ask, onFocus: ask } : undefined
  const requests = useMemo(() => items.map((item) => requestEntryOf(me, item)), [me, items])
  const signs = useMemo(() => rootChangesOf(me).map((change) => signEntryOf(me, change)), [me])
  const names = useHeldNames(signs.map((entry) => entry.change))
  const seen = useSeen(requests, selected, !isLoading)
  const needle = needleOf(conditions.query)
  const visible = sortedEntries(requests.filter((entry) => matchesRequest(entry, conditions)), conditions.sort)
  const { part: words, ask: askWords, failures: wordFailures } = useOnDemand(signWords)
  const needsWords = signs.length > 0 && words === undefined
  useEffect(() => {
    if (needsWords) askWords()
  }, [needsWords, askWords])
  // stand-in-ok(routing): delay drawing signature rows until their words arrive. A loading or retry notice takes their place.
  const visibleSigns = words?.signatureRows(signs, t, names, conditions) ?? []
  const visibleMine = visible.filter(({ item }) => isWaiting(item))
  const inTalk = visible.filter(({ item }) => item.inTalk !== undefined)
  const held = visible.filter(({ item }) => item.held !== undefined)
  const others = conditions.hasOthers ? visible.filter((entry) => !entry.isMine) : []
  const ownCount = visibleMine.length + visibleSigns.length
  // With nothing read there is nothing to search or narrow: the failure has the list.
  const isListLost = error !== null && requests.length === 0 && signs.length === 0
  // What the list shows, out of what it would show with no other condition: what waits for another member is in both only while it is listed.
  const shownCount = needsWords && conditions.kind !== 'request' ? undefined : ownCount + inTalk.length + held.length + others.length
  const allCount = requests.filter((entry) => entry.isMine || conditions.hasOthers).length + signs.length
  // Whoever raised only requests that are not listed would leave the list empty when chosen.
  const raisers = useMemo(() => raisersOf(requests.filter((entry) => entry.isMine || conditions.hasOthers)), [requests, conditions.hasOthers])
  const isFolded = (key: FoldKey) => folded[key] === true && needle === ''
  const isGrouped = inTalk.length > 0 || held.length > 0 || visibleMine.some(({ item }) => item.hasChanged)
  const { ask: askGroups, part: labels, failures } = useOnDemand(groups)
  useEffect(() => {
    if (isGrouped) askGroups()
  }, [isGrouped, askGroups])
  const toggle = (key: FoldKey) => () => setFolded((now) => ({ ...now, [key]: now[key] !== true }))
  const card = (entry: InboxEntry) =>
    entry.type === 'sign' ? (
      <SignCard key={entry.key} entry={entry} isSelected={entry.key === selected} query={conditions.query} isManyOrgs={isManyOrgs} onSelect={() => onSelect(entry.key)} />
    ) : (
      <RequestCard status={labels && <labels.RequestStatus item={entry.item} />} key={entry.key} entry={entry} isSelected={entry.key === selected} isManyOrgs={isManyOrgs} query={conditions.query} isNew={seen[entry.key] === undefined && isWaiting(entry.item)} unread={unreadOf(entry, seen)} onSelect={() => onSelect(entry.key)} />
    )
  const rows = (list: readonly InboxEntry[], label: string) => (
    <div className="inbox-rows" role="listbox" aria-label={label}>
      {list.map(card)}
    </div>
  )
  // What waits for the viewer is one list: answers and signatures together.
  const waiting = sortedEntries<InboxEntry>([...visibleMine, ...visibleSigns], conditions.sort)
  const orderKeys = waiting.map((entry) => entry.key)
  // Requests with the most people waiting come first, followed by changes to sign.
  const runKeys = [...visibleMine.filter((entry) => isToAnswer(entry.item)).sort((one, other) => other.waiting - one.waiting), ...visibleSigns].map((entry) => entry.key)
  const orderId = orderKeys.join('\u0000')
  // The keys are told when the order changes, which `orderId` (their joined text) says; `onOrder` is a state setter and `orderKeys` is made anew at each draw.
  useEffect(() => onOrder(orderKeys), [orderId])
  if (fold?.isFolded === true) {
    const numbered = [...waiting, ...inTalk, ...held, ...others].map((entry) =>
      entry.type === 'sign'
        ? { key: entry.key, title: entry.title, isUnread: false }
        : { key: entry.key, title: entry.item.request.title, isUnread: entry.item.inTalk?.isUnread ?? ((seen[entry.key] === undefined && isWaiting(entry.item)) || unreadOf(entry, seen) > 0) },
    )
    return <FoldedList entries={numbered} selected={selected} onSelect={onSelect} onUnfold={() => fold.onFold(false)} />
  }
  return (
    <section className="inbox" aria-labelledby="inbox-title">
      <header className="inbox-head" {...atTheirPlace}>
        <h1 id="inbox-title">
          <Icon name="inbox" />
          {text.title}
        </h1>
        {isListLost ? null : head.part === undefined ? <NarrowShape /> : <head.part.Narrow me={me} raisers={raisers} conditions={conditions} onChange={setConditions} />}
        {fold === undefined ? null : <IconButton icon="dock" label={text.sidebar.hide} aria-expanded onClick={() => fold.onFold(true)} />}
      </header>
      {isListLost ? null : <InboxTop SearchAndKinds={head.part?.SearchAndKinds} failures={head.failures} onTryAgain={ask} onPointerEnter={atTheirPlace?.onPointerEnter} me={me} raisers={raisers} conditions={conditions} onChange={setConditions} onStart={runKeys.length < 2 ? undefined : (Place) => onStart({ Place, keys: runKeys })} shownCount={shownCount} allCount={error === null && !isSomeUnknown ? allCount : undefined} />}
      {/* When no team was read, the list's own failure says it once; otherwise one line says which teams could not be read. */}
      {error === null ? (
        <TeamsUnread about="requests" isSeen={isSeen} teams={troubled} />
      ) : (
        <InboxFailed error={error} onRetry={onRetry} isSeen={isSeen} />
      )}
      {needsWords && (wordFailures ? <LoadFailed isPart failures={wordFailures} onTryAgain={askWords} waiting={<Skeleton kind="line" />} /> : <Loading quiet><Skeleton kind="line" /></Loading>)}
      {waiting.length === 0 ? null : <section>{rows(waiting, text.title)}</section>}
      {ownCount === 0 && !needsWords && !isLoading && error === null ? (
        isNarrowed(conditions) ? (
          shownCount === 0 ? <NothingMatches onClear={() => setConditions(NO_CONDITIONS)} /> : null
        ) : isSomeUnknown ? null : (
          // Nothing waits only when every team was read: a team that could not be read is said above, and may hold requests.
          <NothingWaits />
        )
      ) : null}
      {isLoading && requests.length > 0 ? (
        <Loading quiet>
          <Skeleton kind="box" />
        </Loading>
      ) : null}
      {!isGrouped ? null : labels ? (
        <labels.RequestGroups inTalk={inTalk} held={held} selected={selected} isLoading={isLoading} isFolded={isFolded} toggle={toggle} rows={rows} />
      ) : failures ? (
        <LoadFailed isPart failures={failures} onTryAgain={askGroups} waiting={<Skeleton kind="line" />} />
      ) : <Skeleton kind="line" />}
      {others.length === 0 ? null : (
        <section>
          <GroupHead mark={<Icon name="person" />} label={text.others} count={others.length} isFolded={isFolded('others')} onToggle={toggle('others')} />
          <GroupBody folded={isFolded('others')}>{rows(others, text.others)}</GroupBody>
        </section>
      )}
      <RecentDecisions me={me} conditions={conditions} isFolded={folded.handled} onFold={(isShut) => setFolded((now) => ({ ...now, handled: isShut }))} selected={selected} onOpen={onSelect} />
    </section>
  )
}
