import { useCallback, useMemo, useRef, useState } from 'react'
import { useI18n } from '@/i18n'
import { recognitionIn } from '@/shared/lib/recognitionIn'
import { SwitchRow } from '@/shared/ui/switch-row'
import { VoiceQuestion } from '@/shared/voice-consent'
import { useVoiceSettings, VOICE_LANGUAGES, type VoiceLanguage } from '@/shared/voice-settings'
import { Fold, Nested, Section } from '../parts/Section'
import { ChoiceRow } from './ChoiceRow'
import { useSpeechHere } from './useSpeechHere'
import '@/i18n/areas/settingsLook'
import '@/i18n/areas/settingsScreen'

/**
 * Voice that sends the speech to a company is on only once that was agreed to: it is asked as the switch is pressed, or as a language is picked that needs it, once for every language. Turned off,
 * the agreement is taken back.
 */
export function InputSection() {
  const { t, locale } = useI18n()
  const text = t.settingsScreen.voice
  const recognition = useMemo(() => recognitionIn(window), [])
  const { settings, language, setOff, setLanguage, agreeToSend } = useVoiceSettings(locale)
  const { isHere, look } = useSpeechHere(recognition, language)
  const [isAsking, setAsking] = useState(false)
  // The language that the question came from, where one was being picked: it is taken with the agreement, and not without it.
  const picked = useRef<VoiceLanguage | undefined>(undefined)
  // A press whose answer from the browser comes after a later press does nothing.
  const lastPress = useRef(0)
  const isOn = recognition !== undefined && !settings.isOff && (settings.maySend || isHere === true)
  const close = useCallback(() => setAsking(false), [])

  /** Does `then` at once where the speech may go, or stays in the browser; else asks first. */
  const unlessSentAway = async (one: VoiceLanguage, then: () => void, from?: VoiceLanguage): Promise<void> => {
    lastPress.current += 1
    const mine = lastPress.current
    if (settings.maySend) return then()
    const staysHere = await look(one)
    if (lastPress.current !== mine) return
    if (staysHere) return then()
    picked.current = from
    setAsking(true)
  }
  const turn = (next: boolean): void => {
    if (next) return void unlessSentAway(language, () => setOff(false))
    lastPress.current += 1
    setOff(true)
  }
  const pick = (next: VoiceLanguage): void => void unlessSentAway(next, () => setLanguage(next), next)
  const agree = (): void => {
    agreeToSend(picked.current)
    close()
  }
  return (
    <Section title={t.settingsLook.input} icon="mic">
      <SwitchRow label={text.use} note={recognition === undefined ? text.unavailable : undefined} checked={isOn} disabled={recognition === undefined} onChange={turn} />
      <Fold isOpen={isOn}>
        <Nested>
          <ChoiceRow label={text.language} options={VOICE_LANGUAGES.map((value) => ({ value, word: text.languages[value] }))} value={language} onChange={pick} />
        </Nested>
      </Fold>
      <VoiceQuestion isOpen={isAsking} onClose={close} onAgree={agree} />
    </Section>
  )
}
