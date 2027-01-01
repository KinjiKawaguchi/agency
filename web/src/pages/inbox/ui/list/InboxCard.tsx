import { useI18n } from '@/i18n'
import { since } from '@/i18n/since'
import { Icon } from '@/icons/Icon'
import { personOf } from '@/entities/person'
import type { FailedAnswer } from '@/entities/request'
import { printable } from '@/shared/printable'
import { isOutcomeUnknown } from '@/shared/refusalCode'
import { PlainButton } from '@/shared/ui/plain-button'
import { WhoFace, WhoName } from '@/entities/participant'
import { CardOf } from '../CardOf'
import { hitOf, type Hit } from '../../model/conditions'
import type { RequestEntry, SignEntry } from '../../model/entries'
import { deciderOf, namedIn, placeOf } from '../../model/entries'
import { PutOff } from '../put-off/Offer'
import type { ReactNode } from 'react'
import { Marked } from './Marked'
import { ViaMark } from '../ViaMark'
import '@/i18n/areas/inboxPage'

interface RequestCardProps {
  entry: RequestEntry
  status?: ReactNode
  isSelected: boolean
  isManyOrgs: boolean
  query: string
  /** How many replies of the team the viewer has not read. */
  unread: number
  isNew?: boolean
  /** The viewer's answer that cannot go, when there is one. */
  stopped?: FailedAnswer | undefined
  onSelect: () => void
}

/** Where the words searched were found, when it is not in the title: the place, and the stretch around them. */
function HitLine({ hit, query }: { hit: Hit; query: string }) {
  const { t } = useI18n()
  const text = t.desk.inbox.card
  return (
    <span className="inbox-hit">
      {hit.source === 'post' ? text.hit(hit.who ?? '' /* stand-in-ok(index): a hit in a post always has the post's author */) : hit.source === 'explanation' ? text.hitFirst : hit.source === 'document' ? text.hitDocument : text.hitOption}
      {hit.isCutBefore ? '…' : ''}
      <Marked text={hit.text} query={query} />
      {hit.isCutAfter ? '…' : ''}
    </span>
  )
}

/** What stops, for the viewer's own request: how many wait, and under the pointer that their work stands until it is decided. For another member's, whose reply it waits for. */
function Waits({ entry }: { entry: RequestEntry }) {
  const inbox = useI18n().t.inboxPage
  const text = inbox.card
  const decider = deciderOf(entry.item)
  if (entry.isMine && entry.waiting === 0) return null
  return (
    <span className={entry.isMine ? 'inbox-waiting is-mine' : 'inbox-waiting'} title={entry.isMine ? text.waitsStop(entry.waiting) : undefined}>
      <Icon name="clock" />
      <span>{entry.isMine ? text.waits(entry.waiting) : decider === undefined ? inbox.others : text.waitsFor(decider)}</span>
    </span>
  )
}

/** A request of the list: the face of who raised it, its title, their name and team, and what has to be known before it is opened. */
export function RequestCard({ entry, status, isSelected, isManyOrgs, query, unread, isNew, stopped, onSelect }: RequestCardProps) {
  const { t, fmt, locale } = useI18n()
  const text = t.desk.inbox.card
  const { request, relayedFor, drafter, held, inTalk } = entry.item
  const hasReply = inTalk === undefined ? unread > 0 : !entry.item.hasChanged && inTalk.isUnread
  const hit = hitOf(entry, query, (name) => personOf(entry.item.view, name)?.label ?? printable(name))
  const when = since(entry.lastAt, { fmt, locale, justNow: t.time.justNow, yesterday: t.inboxPage.yesterday })
  return (
    <div className="inbox-request-row">
      <PlainButton look="bare" className={`inbox-card${isSelected ? ' is-selected' : ''}${entry.isMine && !held && !inTalk ? '' : ' is-quiet'}`} role="option" aria-selected={isSelected} onClick={onSelect}>
        <WhoFace who={{ name: entry.raisedBy, kind: drafter?.kind }} size="md" />
        <span className="inbox-card-words">
          <span className="inbox-when" aria-hidden="true">{when}</span>
          <span className="inbox-title">
            {isNew ? <span className="inbox-new-dot" aria-hidden="true" /> : null}
            <Marked text={request.title} query={query} />
          </span>
          {hit === undefined ? null : <HitLine hit={hit} query={query} />}
          <span className="inbox-sub">
            <CardOf who={namedIn(entry.item.view, drafter)}>
              <WhoName name={<Marked text={entry.raisedBy} query={query} />} team={<Marked text={placeOf(entry, isManyOrgs)} query={query} />} />
            </CardOf>
            {relayedFor === undefined ? null : (
              <span className="inbox-stand-in">
                <Icon name="stand-in" />
                <span>{text.standIn(relayedFor)}</span>
              </span>
            )}
            <Waits entry={entry} />
            {status}
            {stopped === undefined ? null : <span className="failed-answer-label"><Icon name="info" />{isOutcomeUnknown(stopped.code) ? t.inboxPage.decided.unknown : t.inboxPage.failedReply}</span>}
            {hasReply ? <span className="inbox-replied">{t.inboxPage.newReply}</span> : null}
            <ViaMark request={request} />
          </span>
          <span className="sr-only">{when}</span>
        </span>
      </PlainButton>
      {stopped !== undefined ? null : <PutOff item={entry.item} look="row" />}
    </div>
  )
}

/** The row names the change. Its detail gives the full terms and the available ways to sign. */
export function SignCard({ entry, query, isManyOrgs, isSelected, onSelect }: { entry: SignEntry & { title: string }; query: string; isManyOrgs: boolean; isSelected: boolean; onSelect: () => void }) {
  const { t, fmt, locale } = useI18n()
  const when = since(entry.change.receivedAt, { fmt, locale, justNow: t.time.justNow, yesterday: t.inboxPage.yesterday })
  return (
    <PlainButton look="bare" className={`inbox-card inbox-sign${isSelected ? ' is-selected' : ''}`} role="option" aria-selected={isSelected} onClick={onSelect}>
      <span className="inbox-sign-mark">
        <Icon name="sign" />
      </span>
      <span className="inbox-card-words">
        <span className="inbox-when" aria-hidden="true">{when}</span>
        <span className="inbox-title">
          <Marked text={entry.title} query={query} />
        </span>
        <span className="inbox-sub">
          {isManyOrgs ? <span>{entry.orgLabel}</span> : null}
          <span>{t.desk.inbox.card.signOnRoot}</span>
        </span>
        <span className="sr-only">{when}</span>
      </span>
    </PlainButton>
  )
}
