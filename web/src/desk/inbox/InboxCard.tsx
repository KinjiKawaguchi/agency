import { useI18n } from '../../i18n'
import { describeChange } from '../../rootchange/describe'
import { useHeldNames } from '../../rootchange/useHeldNames'
import { personOf } from '../../people/viewer'
import { printable } from '../../shared/printable'
import { hitOf } from './conditions'
import type { RequestEntry, SignEntry } from './entries'
import { deciderOf, placeOf } from './entries'
import { Marked } from './Marked'
import { ViaMark } from './ViaMark'

interface RequestCardProps {
  entry: RequestEntry
  isSelected: boolean
  isManyOrgs: boolean
  query: string
  /** How many replies of the team the viewer has not read. */
  unread: number
  onSelect: () => void
}

/** The sentence that says who raised a request, with the name marked where it holds the words searched. */
function FromName({ sentence, name, query }: { sentence: (name: string) => string; name: string; query: string }) {
  const mark = '\u0001'
  const parts = sentence(mark).split(mark)
  return (
    <>
      {parts[0]}
      <Marked text={name} query={query} />
      {parts[1]}
    </>
  )
}

/** The first line of what a request says, for the wide card. */
const firstLineOf = (context: string): string => context.split('\n').find((line) => line.trim() !== '') ?? '' /* stand-in-ok(optional): a request whose context has no line has nothing to show of it */

export function RequestCard({ entry, isSelected, isManyOrgs, query, unread, onSelect }: RequestCardProps) {
  const { t, fmt } = useI18n()
  const text = t.desk.inbox
  const { request } = entry.item
  const decider = deciderOf(entry.item)
  const hit = hitOf(entry, query, (from) => personOf(entry.item.view, from)?.label ?? printable(from))
  const parts = [
    { id: 'from', node: entry.isMine ? <FromName sentence={text.card.from /* shown-ok(passed): the page's own sentence; the name in it is drawn through `Marked`, from a label made printable */} name={entry.raisedBy} query={query} /> : decider === undefined ? text.card.othersLineUnnamed : text.card.othersLine(decider), className: undefined },
    ...(entry.item.relayedFor === undefined ? [] : [{ id: 'for', node: t.desk.pile.answerFor(entry.item.relayedFor), className: 'pile-for' }]),
    ...(entry.isMine && entry.waiting > 0 ? [{ id: 'waiting', node: text.card.waiting(entry.waiting), className: undefined }] : []),
    ...(entry.posts > 1 ? [{ id: 'posts', node: text.card.posts(entry.posts), className: undefined }] : []),
    ...(unread > 0 ? [{ id: 'new', node: text.card.newReplies(unread), className: 'inbox-new-text' }] : []),
  ]
  return (
    <button className={`inbox-card${isSelected ? ' is-selected' : ''}`} type="button" role="option" aria-selected={isSelected} onClick={onSelect}>
      <span className="inbox-card-top">
        <span className="inbox-card-tags">
          <span className="inbox-tag">
            <Marked text={placeOf(entry, isManyOrgs)} query={query} />
          </span>
          <ViaMark request={request} />
        </span>
        <span className="inbox-when">{fmt.relative(entry.lastAt, t.time.justNow)}</span>
      </span>
      <span className="inbox-title">
        {unread > 0 ? <span className="inbox-new-dot" aria-hidden="true" /> : null}
        <Marked text={request.title} query={query} />
      </span>
      <span className="inbox-snippet">
        <Marked text={firstLineOf(request.context)} query={query} />
      </span>
      {hit === undefined ? null : (
        <span className="inbox-hit">
          {hit.source === 'post' ? text.card.hit(hit.who ?? '' /* stand-in-ok(index): a hit in a post always has the post's author */) : hit.source === 'explanation' ? text.card.hitFirst : hit.source === 'document' ? text.card.hitDocument : text.card.hitOption}
          {hit.isCutBefore ? '…' : ''}
          <Marked text={hit.text} query={query} />
          {hit.isCutAfter ? '…' : ''}
        </span>
      )}
      <span className="inbox-sub">
        {parts.map((part) => (
          <span key={part.id} className={`inbox-sub-part${part.className === undefined ? '' : ` ${part.className}`}`}>
            {part.node}
          </span>
        ))}
      </span>
    </button>
  )
}

/** A change that waits for the root key's signature: it is told with the command that signs it; its detail offers to approve it from this browser where the root's node takes approvals. */
export function SignCard({ entry, query, isManyOrgs, isSelected, onSelect }: { entry: SignEntry; query: string; isManyOrgs: boolean; isSelected: boolean; onSelect: () => void }) {
  const { t, fmt } = useI18n()
  const description = describeChange(entry.change, t.desk.rootChanges, useHeldNames([entry.change]))
  return (
    <li>
      <button type="button" className={`inbox-card inbox-sign${isSelected ? ' is-selected' : ''}`} aria-current={isSelected ? 'true' : undefined} onClick={onSelect}>
        <span className="inbox-card-top">
          <span className="inbox-tag">{isManyOrgs ? entry.orgLabel : null}</span>
          <span className="inbox-when">{fmt.relative(entry.change.receivedAt, t.time.justNow)}</span>
        </span>
        <span className="inbox-title">
          <Marked text={description} query={query} />
        </span>
        <span className="inbox-sub">
          {t.desk.inbox.card.signOnRoot}: <code>agency root-sign</code>
        </span>
      </button>
    </li>
  )
}
