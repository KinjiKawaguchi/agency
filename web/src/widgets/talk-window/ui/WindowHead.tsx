import { useI18n } from '@/i18n'
import type { ShownAgent } from '@/api/conversationAnswers'
import { Icon } from '@/icons/Icon'
import { IconButton } from '@/icons/IconButton'
import { useEffect, useId } from 'react'
import { WhoFace } from '@/entities/participant'
import { onDemand, useOnDemand } from '@/shared/lib/loading'
import { PlainButton } from '@/shared/ui/plain-button'
import type { Dragging } from '../model/useDragging'
import { UnreadCount } from './UnreadCount'
import '@/i18n/areas/talkWindow'
import '@/i18n/areas/talk'

interface HeadProps {
  /** The agent of the open conversation, as the list gives it; none when the list does not (the conversation is then named by the window alone). */
  agent: ShownAgent | undefined
  /** The head is the list's: the way back to the conversation, if there is one, in place of the agent's name. */
  isChoosing: boolean
  canGoBack: boolean
  /** The window is minimized to this head: its name and the button beside it open the window again, and it counts the replies not read yet. */
  isMinimized: boolean
  /** The layout can be changed (a window beside the page: not on a phone). */
  layout: 'floating' | 'docked' | null
  grip: Dragging['grip'] | null
  onChoose: () => void
  onBack: () => void
  onLayout: () => void
  onMinimize: () => void
  onRestore: () => void
  onClose: () => void
}

const way = onDemand(() => import('./WindowPlaces').then((module) => module.AgentWay))

function Team({ agent }: { agent: ShownAgent }) {
  const { ask, part: AgentWay } = useOnDemand(way)
  useEffect(ask, [ask])
  return <small aria-hidden="true">{AgentWay === undefined ? agent.teamLabel : <AgentWay agent={agent} />}</small>
}

/** The other party's name, which opens the choice of a conversation in the open window and opens the window again in the minimized one. */
function Who({ agent, isMinimized, onChoose, onRestore }: Pick<HeadProps, 'agent' | 'isMinimized' | 'onChoose' | 'onRestore'>) {
  const { t } = useI18n()
  const words = t.talkWindow
  const markId = useId()
  const state = agent?.state === 'unknown' ? undefined : agent?.state
  return (
    <PlainButton look="bare" className="tw-who" title={isMinimized ? t.icons.words.open : words.choose}
      aria-expanded={isMinimized ? false : undefined} aria-describedby={state === undefined ? undefined : markId}
      onClick={isMinimized ? onRestore : onChoose}>
      {agent === undefined ? <Icon name="chat" /> : <span aria-hidden="true"><WhoFace who={{ name: agent.label, kind: 'agent' }} size="sm" state={state} markId={markId} /></span>}
      <span className="tw-name">
        <b><span>{agent === undefined ? words.name : agent.label}</span>{isMinimized ? null : <Icon name="open" />}</b>
        {agent === undefined ? null : <Team agent={agent} />}
      </span>{' '}
      {isMinimized ? <UnreadCount agent={agent} /> : null}{' '}
      {agent === undefined ? null : <span className="sr-only">{t.talk.team(agent.teamLabel)}</span>}
    </PlainButton>
  )
}

/**
 * The window's head: the other party's name (it opens the choice of a conversation), and the buttons that dock or float, minimize and close. A floating window is moved by it, and a docked
 * one is taken from the side by it. Minimized, the window is this head alone, where it was: the name and "Expand" open it again.
 */
export function WindowHead({ agent, isChoosing, canGoBack, isMinimized, layout, grip, onChoose, onBack, onLayout, onMinimize, onRestore, onClose }: HeadProps) {
  const { t } = useI18n()
  const words = t.talkWindow
  const gripProps = grip === null ? undefined : grip
  const isListHead = isChoosing && !isMinimized
  return (
    <header className={`tw-head${grip === null ? '' : ' is-grip'}`} {...gripProps}>
      {isListHead ? (
        <>
          {canGoBack ? <IconButton icon="back" label={words.back} className="tw-button" onClick={onBack} /> : null}
          <h2 className="tw-title">
            <Icon name="chat" />{words.choose}
          </h2>
        </>
      ) : (
        <Who agent={agent} isMinimized={isMinimized} onChoose={onChoose} onRestore={onRestore} />
      )}
      {layout === null || isMinimized ? null : (
        <IconButton label={layout === 'floating' ? words.dock : words.float} icon={layout === 'floating' ? 'dock' : 'float'} className="tw-button" onClick={onLayout} />
      )}
      {isMinimized ? <IconButton icon="up" label={t.icons.words.open} className="tw-button tw-restore" aria-expanded={false} onClick={onRestore} /> : <IconButton icon="minimize" label={words.minimize} className="tw-button" onClick={onMinimize} />}
      <IconButton icon="close" label={words.close} className="tw-button" onClick={onClose} />
    </header>
  )
}
