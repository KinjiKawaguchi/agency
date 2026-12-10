import { useI18n } from '../i18n'
import type { ShownAgent } from '../api/conversationAnswers'
import { Icon } from '../icons/Icon'
import { IconButton } from '../icons/IconButton'
import { Face } from '../people/Face'
import type { Dragging } from './useDragging'
import '../i18n/areas/talkWindow'
import '../i18n/areas/talk'

interface HeadProps {
  /** The agent of the open conversation, as the list gives it; none when the list does not (the conversation is then named by the window alone). */
  agent: ShownAgent | undefined
  /** The head is the list's: the way back to the conversation, if there is one, in place of the agent's name. */
  isChoosing: boolean
  canGoBack: boolean
  /** The layout can be changed (a window beside the page: not on a phone). */
  layout: 'floating' | 'docked' | null
  grip: Dragging['grip'] | null
  onChoose: () => void
  onBack: () => void
  onLayout: () => void
  onMinimize: () => void
  onClose: () => void
}

/** The window's head: the other party's name (it opens the choice of a conversation), and the buttons that dock or float, minimize and close. A floating window is moved by it. */
export function WindowHead({ agent, isChoosing, canGoBack, layout, grip, onChoose, onBack, onLayout, onMinimize, onClose }: HeadProps) {
  const { t } = useI18n()
  const words = t.talkWindow
  const gripProps = grip === null ? undefined : grip
  return (
    <header className={`tw-head${grip === null ? '' : ' is-grip'}`} {...gripProps}>
      {isChoosing ? (
        <>
          {canGoBack ? <IconButton icon="back" className="tw-button" onClick={onBack} /> : null}
          <h2 className="tw-who">
            <b>{words.choose}</b>
          </h2>
        </>
      ) : (
        <>
          {agent === undefined ? null : <Face label={agent.label} kind="agent" size="sm" />}
          <button type="button" className="tw-who" title={words.choose} onClick={onChoose}>
            <b>
              {agent === undefined ? words.name : agent.label}
              <Icon name="open" />
            </b>{' '}
            {agent === undefined ? null : <span>{t.talk.team(agent.teamLabel)}</span>}
          </button>
        </>
      )}
      {layout === null || isChoosing ? null : (
        <button type="button" className="icon-button tw-button" title={layout === 'floating' ? words.dock : words.float} aria-label={layout === 'floating' ? words.dock : words.float} onClick={onLayout}>
          <span className={`tw-glyph is-${layout === 'floating' ? 'dock' : 'float'}`} aria-hidden="true" />
        </button>
      )}
      <IconButton icon="open" label={words.minimize} className="tw-button" onClick={onMinimize} />
      <IconButton icon="close" label={words.close} className="tw-button" onClick={onClose} />
    </header>
  )
}
