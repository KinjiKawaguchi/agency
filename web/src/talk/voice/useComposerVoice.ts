import { useNavigate } from '@tanstack/react-router'
import { useMemo } from 'react'
import { useI18n } from '../../i18n'
import { recognitionIn, type RecognitionClass, type VoiceLanguage } from './recognizer'
import { useVoiceSettings, type VoiceChoices } from './settings'
import { useVoice, type Voice } from './useVoice'

export interface ComposerVoice {
  /** The browser's recognition; none where it has none or the page is not a secure context, and then no voice is drawn. */
  recognition: RecognitionClass | undefined
  choices: VoiceChoices
  voice: Voice
  /**
   * What the microphone does when it is pressed: listens, or stops listening; and when voice is off, or the browser sends the audio away and the owner has not agreed to that, opens the
   * voice row of the settings, where both are chosen. Nothing about voice is chosen under the field.
   */
  press: () => void
}

/** Voice for a field: what the browser recognizes is handed to `onWords` (with the language it was spoken in), and nowhere else. */
export function useComposerVoice(onWords: (words: string, language: VoiceLanguage) => void): ComposerVoice {
  const { locale } = useI18n()
  const recognition = useMemo(() => recognitionIn(window), [])
  const choices = useVoiceSettings(locale)
  const { language, settings } = choices
  const navigate = useNavigate()
  const openSettings = (): void => void navigate({ to: '/settings', search: { item: 'voice' } })
  const voice = useVoice({ recognition, language, hasAgreed: settings.agreedToSend.includes(language), onNeedsAgreement: openSettings, onWords: (words) => onWords(words, language) })
  const press = (): void => {
    if (settings.isOff) openSettings()
    else voice.press()
  }
  return { recognition, choices, voice, press }
}
