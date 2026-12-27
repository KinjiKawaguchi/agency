import { useEffect, useMemo, useState } from 'react'
import { useI18n } from '@/i18n'
import { Button } from '@/shared/ui/button'
import { Item, ItemActions, ItemContent, ItemDescription, ItemTitle } from '@/shared/ui/item'
import { SwitchRow } from '@/shared/ui/switch-row'
import { isOnDevice, recognitionIn, VOICE_LANGUAGES, type RecognitionClass, type VoiceLanguage } from '@/talk/voice/recognizer'
import { useVoiceSettings } from '@/talk/voice/settings'
import { Fold, Nested, Section } from '../parts/Section'
import { ChoiceRow } from './ChoiceRow'
import '@/i18n/areas/settingsLook'
import '@/i18n/areas/settingsScreen'

/** Whether this browser sends the speech of a language to its maker's service to turn it into text. Until it has said so, nothing is asked. */
function useSendsAway(recognition: RecognitionClass | undefined, language: VoiceLanguage, isActive: boolean): boolean {
  const [away, setAway] = useState<VoiceLanguage | undefined>(undefined)
  useEffect(() => {
    if (recognition === undefined || !isActive) return
    let isCurrent = true
    void isOnDevice(recognition, language).then((isLocal) => {
      if (isCurrent) setAway(isLocal ? undefined : language)
    })
    return () => {
      isCurrent = false
    }
  }, [recognition, language, isActive])
  return away === language
}

function Consent({ onAgree }: { onAgree: () => void }) {
  const { t } = useI18n()
  const text = t.settingsLook.consent
  return (
    <Item>
      <ItemContent>
        <ItemTitle>{text.title}</ItemTitle>
        <ItemDescription>{text.about}</ItemDescription>
      </ItemContent>
      <ItemActions>
        <Button size="sm" onClick={onAgree}>
          {t.settingsScreen.voice.agree}
        </Button>
      </ItemActions>
    </Item>
  )
}

export function InputSection() {
  const { t, locale } = useI18n()
  const text = t.settingsScreen.voice
  const recognition = useMemo(() => recognitionIn(window), [])
  const { settings, language, setOff, setLanguage, agreeToSend } = useVoiceSettings(locale)
  const isOn = recognition !== undefined && !settings.isOff
  const sendsAway = useSendsAway(recognition, language, isOn)
  return (
    <Section title={t.settingsLook.input} icon="mic">
      <SwitchRow label={text.use} note={recognition === undefined ? text.unavailable : undefined} checked={isOn} disabled={recognition === undefined} onChange={(next) => setOff(!next)} />
      <Fold isOpen={isOn}>
        <Nested>
          <ChoiceRow label={text.language} options={VOICE_LANGUAGES.map((value) => ({ value, word: text.languages[value] }))} value={language} onChange={setLanguage} />
          {sendsAway && !settings.agreedToSend.includes(language) ? <Consent onAgree={() => agreeToSend(language)} /> : null}
        </Nested>
      </Fold>
    </Section>
  )
}
