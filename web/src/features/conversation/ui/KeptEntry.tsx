import { useEffect, useRef, useState } from 'react'
import { writeTail } from '@/api/writeFailure'
import { useI18n } from '@/i18n'
import type { Messages } from '@/i18n/en'
import { MESSAGE_ANCHOR, type KeptMessage } from '@/outbox/entry'
import { useOutbox } from '@/outbox/OutboxProvider'
import { PlainButton } from '@/shared/ui/plain-button'
import { writeAgain } from '../model/writeAgain'
import { SignIn } from './DockNotice'
import '@/i18n/areas/chatState'
import '@/i18n/areas/talkRefusal'
import { RequestMentions } from './RequestMentions'
import { NotGone, OwnText, Said } from './Said'
import { useMessageSending } from './Sending'
import './thread.css'
import '@/i18n/areas/talk'

/** A status by itself can be a stale write token or an unknown target. Only the matching code rules out a retry. */
function permanentReason(t: Messages, { status, code }: KeptMessage): string | undefined {
  if (status === 403 && code === 'messageNotAllowed') return t.talkRefusal.messageNotAllowed
  if (status === 404 && code === 'agentGone') return t.talkRefusal.agentGone
  if (status === 404 && code === 'teamGone') return t.talkRefusal.teamGone
  return undefined
}

/** Why a message was not sent, as what follows the few words of its line. */
function whyNotSent(t: Messages, entry: KeptMessage): string {
  if (entry.isUnreachable === true) return t.chatState.homeNotReached
  const what = t.talk.keptState.failed
  const ofHome = { ...t, app: { ...t.app, writeNotAccepted: t.chatState.homeNotAccepted, writeRefused: t.chatState.homeRefused } }
  const sentence = t.app.writeFailure(what, writeTail(ofHome, entry.status, entry.reason, entry.code))
  return sentence.startsWith(what) ? sentence.slice(what.length) : sentence
}

/**
 * A message of the owner's that the node's copy has not replaced yet: kept on this device and sent as often as it takes, or taken by the node and waiting for the
 * conversation to hold it. It shows as written, in its place at the end, and paler until the node's copy takes its place; when the sending stopped it says so instead,
 * with the way to send it again, or to write it again once its hour is over, and the way to discard it, which drops it.
 */
export function KeptEntry({ entry, isAfterPause, isComing }: { entry: KeptMessage; isAfterPause: boolean; isComing: boolean }) {
  const { t } = useI18n()
  const outbox = useOutbox()
  const { note } = useMessageSending()
  const row = useRef<HTMLLIElement>(null)
  const words = t.talk.keptState
  const isStopped = entry.phase === 'failed'
  const permanent = permanentReason(t, entry)
  const canWriteAgain = entry.isUnreachable === true
  const canRetry = permanent === undefined && !canWriteAgain
  // Without a box to write in, nothing would take the words.
  const hasNoBox = note?.kind === 'off' || note?.kind === 'takes'
  const takeUp = () => {
    const isTakenUp = writeAgain({ org: entry.org, team: entry.team, talkWith: entry.talkWith, text: entry.signed.body.text })
    if (isTakenUp) outbox.discard(entry.id)
  }
  const [wasStopped, setWasStopped] = useState(!isComing && isStopped)
  // Sending the same signed message again can fail afresh.
  if (wasStopped && !isStopped) setWasStopped(false)
  const isTaken = outbox.takenMessages.some((one) => one.id === entry.id)
  const isPaused = outbox.isPaused && !isStopped && !isTaken
  const sending = entry.phase === 'sending'
    ? { state: 'sending', what: words.sending, why: words.sendingWhy } as const
    : { state: 'sending', what: t.chatState.notSent, why: t.chatState.reconnect } as const
  // A link to a message that did not go opens its conversation at it.
  useEffect(() => {
    if (window.location.hash === `#${MESSAGE_ANCHOR}${entry.id}`) row.current?.scrollIntoView?.({ block: 'nearest' })
  }, [entry.id])
  return (
    <li ref={row} id={`${MESSAGE_ANCHOR}${entry.id}`} className={`talk-item is-mine is-kept is-${entry.phase}${isComing ? ' is-coming' : ''}`}>
      <Said who={t.talk.youWrote} isMine at={entry.createdAt} isAfterPause={isAfterPause}>
        <OwnText text={entry.signed.body.text} isPaused={isPaused} waiting={isStopped || isPaused ? undefined : sending} />
        <RequestMentions text={entry.signed.body.text} />
        {isPaused ? (
          <div className="talk-refusal">
            <NotGone state="failed" what={t.chatState.signedOut}>{t.chatState.resume}</NotGone>
            <SignIn />
          </div>
        ) : null}
        {isStopped ? (
          <div className="talk-refusal">
            <NotGone announce={!wasStopped} state="failed" what={t.talkRefusal.notSent}>
              {permanent ?? whyNotSent(t, entry)}
            </NotGone>
            <span className="talk-actions">
              {canRetry ? <PlainButton look="outline" onClick={() => outbox.sendAgain(entry.id)}>{t.chatState.sendAgain}</PlainButton> : null}
              {canWriteAgain ? <PlainButton look="outline" disabled={hasNoBox} onClick={takeUp}>{t.talkRefusal.writeAgain}</PlainButton> : null}
              <PlainButton look={canRetry || canWriteAgain ? 'ghost' : 'outline'} onClick={() => outbox.discard(entry.id)}>
                {t.desk.tray.discard}
              </PlainButton>
            </span>
          </div>
        ) : null}
      </Said>
    </li>
  )
}
