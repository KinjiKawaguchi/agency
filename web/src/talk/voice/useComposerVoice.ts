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
}

/** Voice for a field: what the browser recognizes is handed to `onWords` (with the language it was spoken in), and nowhere else. */
export function useComposerVoice(onWords: (words: string, language: VoiceLanguage) => void): ComposerVoice {
  const { locale } = useI18n()
  const recognition = useMemo(() => recognitionIn(window), [])
  const choices = useVoiceSettings(locale)
  const { language, settings, agreeToSend } = choices
  const voice = useVoice({ recognition, language, hasAgreed: settings.agreedToSend.includes(language), onAgree: agreeToSend, onWords: (words) => onWords(words, language) })
  return { recognition, choices, voice }
}
