import { useI18n } from '@/i18n'
import type { ShownAgent } from '@/api/conversationAnswers'
import { Icon } from '@/icons/Icon'
import { IconButton } from '@/icons/IconButton'
import { Face } from '@/people/Face'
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

/** The other party's name, which opens the choice of a conversation in the open window and opens the window again in the minimized one. */
function Who({ agent, isMinimized, onChoose, onRestore }: Pick<HeadProps, 'agent' | 'isMinimized' | 'onChoose' | 'onRestore'>) {
  const { t } = useI18n()
  const words = t.talkWindow
  return (
    <>
      {agent === undefined ? null : <Face label={agent.label} kind="agent" size="sm" />}
      <PlainButton look="bare" className="tw-who" title={isMinimized ? t.icons.words.open : words.choose} aria-expanded={isMinimized ? false : undefined} onClick={isMinimized ? onRestore : onChoose}>
        <b>
          {agent === undefined ? words.name : agent.label}
          {isMinimized ? null : <Icon name="open" />}
          {isMinimized ? <UnreadCount agent={agent} /> : null}
        </b>{' '}
        {agent === undefined ? null : <span>{t.talk.team(agent.teamLabel)}</span>}
      </PlainButton>
    </>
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
          {canGoBack ? <IconButton icon="back" className="tw-button" onClick={onBack} /> : null}
          <h2 className="tw-who">
            <b>{words.choose}</b>
          </h2>
        </>
      ) : (
        <Who agent={agent} isMinimized={isMinimized} onChoose={onChoose} onRestore={onRestore} />
      )}
      {layout === null || isChoosing || isMinimized ? null : (
        <IconButton icon={layout === 'floating' ? 'dock' : 'float'} className="tw-button" onClick={onLayout} />
      )}
      {isMinimized ? <IconButton icon="open" className="tw-button tw-restore" aria-expanded={false} onClick={onRestore} /> : <IconButton icon="minimize" className="tw-button" onClick={onMinimize} />}
      <IconButton icon="close" label={words.close} className="tw-button" onClick={onClose} />
    </header>
  )
}
