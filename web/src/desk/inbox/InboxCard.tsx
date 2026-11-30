import { useI18n } from '../../i18n'
import { describeChange } from '../../rootchange/describe'
import { personOf } from '../../people/viewer'
import { printable } from '../../shared/printable'
import { hitOf } from './conditions'
import type { RequestEntry, SignEntry } from './entries'
import { placeOf } from './entries'
import { Marked } from './Marked'

interface RequestCardProps {
  entry: RequestEntry
  isSelected: boolean
  isManyOrgs: boolean
  query: string
  /** How many replies of the team the viewer has not read. */
  unread: number
  onSelect: () => void
}

/** The first line of what a request says, for the wide card. */
const firstLineOf = (context: string): string => context.split('\n').find((line) => line.trim() !== '') ?? '' /* stand-in-ok(optional): a request whose context has no line has nothing to show of it */

export function RequestCard({ entry, isSelected, isManyOrgs, query, unread, onSelect }: RequestCardProps) {
  const { t, fmt } = useI18n()
  const text = t.desk.inbox
  const { request } = entry.item
  const hit = hitOf(entry, query, (from) => personOf(entry.item.view, from)?.label ?? printable(from))
  const parts = [
    { id: 'from', text: entry.isMine ? text.card.from(entry.raisedBy) : entry.item.decider === undefined ? text.card.othersLineUnnamed : text.card.othersLine(entry.item.decider.label), className: undefined },
    ...(entry.item.relayedFor === undefined ? [] : [{ id: 'for', text: t.desk.pile.answerFor(entry.item.relayedFor), className: 'pile-for' }]),
    ...(entry.isMine && entry.waiting > 0 ? [{ id: 'waiting', text: text.card.waiting(entry.waiting), className: undefined }] : []),
    ...(entry.posts > 1 ? [{ id: 'posts', text: text.card.posts(entry.posts), className: undefined }] : []),
    ...(unread > 0 ? [{ id: 'new', text: text.card.newReplies(unread), className: 'inbox-new-text' }] : []),
  ]
  return (
    <button className={`inbox-card${isSelected ? ' is-selected' : ''}`} type="button" role="option" aria-selected={isSelected} onClick={onSelect}>
      <span className="inbox-card-top">
        <span className="inbox-tag">{placeOf(entry, isManyOrgs)}</span>
        <span className="inbox-when">{fmt.relative(entry.lastAt, t.time.justNow)}</span>
      </span>
      <span className="inbox-title">
        {unread > 0 ? <span className="inbox-new-dot" role="img" aria-label={text.card.newMark} /> : null}
        <Marked text={request.title} query={query} />
      </span>
      <span className="inbox-snippet">
        <Marked text={firstLineOf(request.context)} query={query} />
      </span>
      {hit === undefined ? null : (
        <span className="inbox-hit">
          {text.card.hit(hit.who)}
          {hit.isCutBefore ? '…' : ''}
          <Marked text={hit.text} query={query} />
          {hit.isCutAfter ? '…' : ''}
        </span>
      )}
      <span className="inbox-sub">
        {parts.map((part) => (
          <span key={part.id} className={`inbox-sub-part${part.className === undefined ? '' : ` ${part.className}`}`}>
            {part.text}
          </span>
        ))}
      </span>
    </button>
  )
}

/** A change that waits for the root key's signature: it is told with the command that signs it, as it cannot be signed in a browser. */
export function SignCard({ entry, query, isManyOrgs }: { entry: SignEntry; query: string; isManyOrgs: boolean }) {
  const { t, fmt } = useI18n()
  const description = describeChange(entry.change, t.desk.rootChanges)
  return (
    <li className="inbox-card inbox-sign">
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
    </li>
  )
}
