import type { RequestHold } from '@/api/clientApi'
import type { DeskItem } from '@/entities/request'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { PlainButton } from '@/shared/ui/plain-button'
import '@/i18n/areas/putOff'
import { useHold } from '../put-off/useHold'
import { timeWord } from '../put-off/words'
import './heldCard.css'

interface HeldCardProps {
  item: DeskItem
  held: RequestHold
  /** Opens the next request that waits; none where none does. */
  onNext: (() => void) | undefined
}

/** Over a request that was put off: until when, with the way to take it back at once and on to the next one. It can still be answered as it is. */
export function HeldCard({ item, held, onNext }: HeldCardProps) {
  const { t, fmt } = useI18n()
  const text = t.putOff
  const { isBusy, takeBack } = useHold(item)
  return (
    <div className="request-held" role="status">
      <Icon name="clock" />
      <span>{held.until === undefined ? text.was : text.wasUntil(timeWord(t, fmt, held.until, new Date()))}</span>
      <PlainButton look="ghost" className="disabled:opacity-50" disabled={isBusy} onClick={takeBack}>
        {text.takeBack}
      </PlainButton>
      {onNext === undefined ? null : (
        <PlainButton look="outline" onClick={onNext}>
          {text.next}
        </PlainButton>
      )}
    </div>
  )
}
