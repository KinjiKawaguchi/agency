import type { RequestHold } from '@/api/clientApi'
import type { DeskItem } from '@/entities/request'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { Button } from '@/shared/ui/button'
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
      <Button variant="ghost" size="sm" disabled={isBusy} onClick={takeBack}>
        {text.takeBack}
      </Button>
      {onNext === undefined ? null : (
        <Button variant="outline" size="sm" onClick={onNext}>
          {text.next}
        </Button>
      )}
    </div>
  )
}
