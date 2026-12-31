import { WhoFace } from '@/entities/participant'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { PlainButton } from '@/shared/ui/plain-button'
import type { Choice } from '../model/place'
import './conversationList.css'
import '@/i18n/areas/talk'

/** What the list is kept to now, each to be taken off with one press. */
export function Chips({ chosen, onChange }: { chosen: readonly Choice[]; onChange: (chosen: readonly Choice[]) => void }) {
  const { t } = useI18n()
  const words = t.talk.head
  if (chosen.length === 0) return null
  return (
    <div className="talk-chips" role="group" aria-label={words.inForce}>
      {chosen.map((choice) => (
        <PlainButton
          key={choice.key}
          look="bare"
          className="talk-chip"
          title={words.removeHint}
          aria-label={words.remove(choice.name)}
          onClick={() => onChange(chosen.filter((one) => one.key !== choice.key))}
        >
          {choice.kind === 'agent' ? <WhoFace who={{ name: choice.name, kind: 'agent' }} size="xs" /> : <Icon name="org" />}
          <span>{choice.name}</span>
          <Icon name="close" />
        </PlainButton>
      ))}
    </div>
  )
}
