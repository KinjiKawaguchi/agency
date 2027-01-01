import { Link } from '@tanstack/react-router'
import { chatFailureText } from '@/api/failure'
import { WhoFace } from '@/entities/participant'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import type { StateKind } from '@/icons/registry'
import { LoadNotice } from '@/shared/lib/loading'
import { AlertMark } from '@/shared/ui/alert-mark'
import { LaterInfo } from '@/shared/LaterInfo'
import { NotThere } from '@/shared/ui/not-there'
import { PlainButton, plainLook } from '@/shared/ui/plain-button'
import './states.css'
import '@/i18n/areas/chatState'
import '@/i18n/areas/talkRefusal'
import '@/i18n/areas/talk'

/** That the agent is at it: three dots that rise in turn, and the words, in the place where the reply will come. */
export function Waiting() {
  const { t } = useI18n()
  return (
    <p className="talk-waiting" role="status">
      <span className="talk-dots" aria-hidden="true">
        <i />
        <i />
        <i />
      </span>
      {t.chatState.awaiting}
    </p>
  )
}

/** A reply held back: a dashed frame and a mark to press, which no reply's text can make. The reason stands behind the mark. */
export function HeldLine() {
  const { t } = useI18n()
  return (
    <p className="talk-held">
      <LaterInfo said={t.chatState.notShown} label={t.talk.more(t.chatState.notShown)}>{t.chatState.notShownWhy}</LaterInfo>
    </p>
  )
}

/** A chat in which nothing was written: the face of the agent with its state, and one line. */
export function Nothing({ name, state }: { name: string; state: StateKind | undefined }) {
  const { t } = useI18n()
  return (
    <div className="muted talk-empty">
      <WhoFace who={{ name, kind: 'agent' }} size="md" state={state} />
      <p>{t.chatState.noMessages}</p>
    </div>
  )
}

/** A chat that is not there, with the way back to the list where the page has no other. */
export function ChatNotThere({ isInWindow, code }: { isInWindow: boolean; code?: string | undefined }) {
  const { t } = useI18n()
  const why = code === 'agentGone' ? t.talkRefusal.agentGone : code === 'teamGone' ? t.talkRefusal.teamGone : t.chatState.notFoundWhy
  return (
    <NotThere line={<LaterInfo said={t.chatState.notFound} label={t.talk.more(t.chatState.notFound)} isTrouble>{why}</LaterInfo>}>
      {isInWindow ? null : <Link to="/talk" data-slot="button" className={plainLook('outline')}>{t.chatState.toList}</Link>}
    </NotThere>
  )
}

/** A chat that could not be read at all: the node is out of reach, or refused, and can be asked again. */
export function ReadFailed({ error, onAgain }: { error: Error; onAgain: () => void }) {
  const { t } = useI18n()
  return (
    <LoadNotice line={chatFailureText(t, error)}>
      <PlainButton look="outline" onClick={onAgain}>{t.chatState.readAgain}</PlainButton>
    </LoadNotice>
  )
}

/** A later read failed: what is shown is what was read last. */
export function StaleLine({ onAgain }: { onAgain: () => void }) {
  const { t } = useI18n()
  return (
    <div className="talk-notice is-trouble talk-stale" role="status">
      <span className="talk-notice-line">
        <AlertMark />
        <strong>{t.chatState.latestFailed}</strong>
      </span>
      <PlainButton look="outline" onClick={onAgain}>{t.chatState.readAgain}</PlainButton>
    </div>
  )
}

/** The way to the newest entry, over the box, while the owner reads above it; with words once a reply came meanwhile. */
export function ToNewest({ hasNew, onPress }: { hasNew: boolean; onPress: () => void }) {
  const { t } = useI18n()
  const name = hasNew ? t.chatState.newReply : t.chatState.toNewest
  return (
    <PlainButton look="outline" className={hasNew ? 'talk-to-end has-new' : 'talk-to-end'} title={name} aria-label={name} onClick={onPress}>
      {hasNew ? name : null}
      <Icon name="up" />
    </PlainButton>
  )
}
