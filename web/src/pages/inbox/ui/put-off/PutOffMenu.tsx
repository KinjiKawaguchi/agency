import { useState } from 'react'
import { timestampOf } from '@/shared/signed-text'
import { useI18n } from '@/i18n'
import { Info } from '@/shared/ui/info'
import { holdTimes } from './times'
import { timeWord } from './words'
import { PlainButton } from '@/shared/ui/plain-button'
import '@/i18n/areas/putOff'
import './putOffMenu.css'

/** The times a request can come back at, each with the time it means, as they are when the menu opens. */
export function PutOffMenu({ onChoose }: { onChoose: (until: Date | undefined) => void }) {
  const { t, fmt } = useI18n()
  const text = t.putOff
  const [now] = useState(() => new Date())
  return (
    <>
      <p className="put-off-about">
        {text.backAt}
        <Info label={text.aboutAuthor}>{text.author}</Info>
      </p>
      {holdTimes(now).map(({ choice, at }) => (
        <PlainButton look="bare" key={choice} className="put-off-choice" onClick={() => onChoose(at)}>
          <span>{text.choices[choice]}</span>
          {at === undefined ? null : <small>{timeWord(t, fmt, timestampOf(at), now)}</small>}
        </PlainButton>
      ))}
    </>
  )
}
