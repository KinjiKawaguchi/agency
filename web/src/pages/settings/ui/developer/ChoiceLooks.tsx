import { useId, useState } from 'react'
import { useI18n } from '@/i18n'
import { TRIALS, useTrial, type LookOf } from '@/shared/lib/trials'
import { Choice } from '@/shared/ui/choice'
import { RadioGroup, RadioGroupItem } from '@/shared/ui/radio-group'
import './choiceLooks.css'
import '@/i18n/areas/settingsDeveloper'

const PERIODS = ['day', 'week', 'month'] as const
type Period = (typeof PERIODS)[number]
const AFTER: Readonly<Record<Period, Period>> = { day: 'week', week: 'month', month: 'day' }

/** The looks a choice can have, each drawn as it looks. The one that is picked moves on by one value, so that its motion is seen too. */
export function ChoiceLooks() {
  const text = useI18n().t.settingsDeveloper
  const name = useId()
  const { look, setLook } = useTrial('choice')
  const [shown, setShown] = useState<Partial<Record<LookOf<'choice'>, Period>>>({})
  const periodOf = (one: LookOf<'choice'>): Period => shown[one] ?? 'day'
  const pick = (value: unknown): void => {
    const next = TRIALS.choice.find((one) => one === value)
    if (next === undefined) return
    setLook(next)
    setShown((now) => ({ ...now, [next]: AFTER[now[next] ?? 'day'] }))
  }
  const options = PERIODS.map((value) => ({ value, word: text.periods[value] }))
  return (
    <RadioGroup className="choice-looks" aria-label={text.choice} value={look} onValueChange={(value) => pick(value)}>
      {TRIALS.choice.map((one) => (
        <label key={one}>
          <RadioGroupItem value={one} aria-labelledby={`${name}-${one}`} />
          <span id={`${name}-${one}`} className="sr-only">
            {text.looks[one]}
          </span>
          {/* A picture of the choice: the press on it picks the look. */}
          <span inert>
            <Choice label={text.looks[one]} look={one} options={options} value={periodOf(one)} onChange={() => undefined} />
          </span>
        </label>
      ))}
    </RadioGroup>
  )
}
