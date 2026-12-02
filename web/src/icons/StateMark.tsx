import { useI18n } from '../i18n'
import { Icon } from './Icon'
import { stateId, type IconName, type StateKind } from './registry'
import '../i18n/areas/core'

/**
 * What a participant is doing, as one mark for people and agents and never colour alone: working is a filled dot, idle a ring, not running a dashed ring. It says its word to a screen reader;
 * a list or a tree shows the mark alone, and a person's or an agent's own screen shows the word beside it.
 */
export function StateMark({ kind, label }: { kind: StateKind; label?: string }) {
  const { t } = useI18n()
  const word = label ?? t.icons.states[kind]
  return (
    <svg className={`state-mark is-${kind}`} viewBox="0 0 24 24" role="img" aria-label={word} focusable="false">
      <title>{word}</title>
      <circle className="state-ring" cx="12" cy="12" r="8" />
      <use href={`#${stateId(kind)}`} />
    </svg>
  )
}

/** The person or agent icon with its state: the mark at the icon's bottom-right corner, and the icon at half strength when it is not running. */
export function ParticipantMark({ who, kind, label }: { who: Extract<IconName, 'person' | 'agent'>; kind: StateKind; label?: string }) {
  return (
    <span className={`participant-mark${kind === 'away' ? ' is-away' : ''}`}>
      <Icon name={who} />
      <StateMark kind={kind} {...(label === undefined ? {} : { label })} />
    </span>
  )
}
