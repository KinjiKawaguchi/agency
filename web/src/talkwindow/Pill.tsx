import { useEffect, useRef, type CSSProperties } from 'react'
import type { ShownAgent } from '../api/conversationAnswers'
import { useI18n } from '../i18n'
import { Icon } from '../icons/Icon'
import { Face } from '../people/Face'
import '../i18n/areas/talkWindow'
import '../i18n/areas/talk'

/** A count above this is drawn as "99+"; its name keeps the exact number. */
const MOST_SHOWN = 99

interface PillProps {
  /** The agent of the kept conversation, as the list gives it. A window that was closed, or whose conversation the list no longer has, is the launcher: it names no one. */
  agent: ShownAgent | undefined
  style: CSSProperties
  /** The window was just minimized or closed with the keyboard on it, so the focus is not lost with the button: it goes to the tab. */
  takesFocus: boolean
  onPress: () => void
}

/**
 * The small round tab: the minimized window (the other party's name and the replies of that conversation not read yet, as the node counts them, and none when it does not) and, after the
 * window was closed, the launcher that says only "Talk". Pressing it opens the window as it was.
 */
export function Pill({ agent, style, takesFocus, onPress }: PillProps) {
  const { t, fmt } = useI18n()
  const tab = useRef<HTMLButtonElement>(null)
  useEffect(() => {
    if (takesFocus) tab.current?.focus()
  }, [takesFocus])
  const unread = agent?.unread !== undefined && agent.unread > 0 ? agent.unread : undefined
  return (
    <button type="button" className="tw-pill" ref={tab} style={style} title={agent === undefined ? undefined : t.talk.open(agent.label)} onClick={onPress}>
      {agent === undefined ? <Icon name="chat" /> : <Face label={agent.label} kind="agent" size="sm" />}
      <span>{agent === undefined ? t.talkWindow.name : agent.label}</span>{' '}
      {unread === undefined ? null : (
        <>
          <span className="tw-count" aria-hidden="true">{unread > MOST_SHOWN ? `${fmt.integer(MOST_SHOWN)}+` : fmt.integer(unread)}</span>{' '}
          <span className="sr-only">{t.desk.inbox.card.newReplies(unread)}</span>
        </>
      )}
      {agent === undefined ? null : <Icon name="open" />}
    </button>
  )
}
