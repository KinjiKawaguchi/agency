import { useNavigate } from '@tanstack/react-router'
import { useCallback, useEffect, useMemo, useState } from 'react'
import { useI18n } from '@/i18n'
import { recognitionIn } from '@/shared/lib/recognitionIn'
import { holdVoice } from '@/shared/voice'
import type { VoiceQuestionProps } from '@/shared/voice-consent'
import { mayListen, useVoice, useVoiceSettings, type RecognitionClass, type Voice, type VoiceChoices, type VoiceLanguage } from '@/shared/voice-recognition'

export interface ComposerVoice {
  /** The browser's recognition; none where it has none or the page is not a secure context, and then no voice is drawn. */
  recognition: RecognitionClass | undefined
  choices: VoiceChoices
  voice: Voice
  /**
   * What the microphone does when it is pressed: listens, or stops listening. When the browser sends the audio away and the owner has not agreed to that, it asks first (`question`);
   * when voice was turned off, it opens the settings, where it is turned on.
   */
  press: () => void
  question: VoiceQuestionProps
  /** Stops at once, and takes the question away: what it was asked for is no longer there. */
  stop: () => void
}

/** Voice for a field: what the browser recognizes is handed to `onWords` (with the language it was spoken in), and nowhere else. */
export function useComposerVoice(onWords: (words: string, language: VoiceLanguage) => void): ComposerVoice {
  const { locale } = useI18n()
  const recognition = useMemo(() => recognitionIn(window), [])
  const choices = useVoiceSettings(locale)
  const { language, settings, agreeToSend } = choices
  const navigate = useNavigate()
  const [isAsking, setAsking] = useState(false)
  const close = useCallback(() => setAsking(false), [])
  const voice = useVoice({ recognition, language, onNeedsAgreement: () => setAsking(true), onWords: (words) => onWords(words, language) })
  // A send, or voice turned off meanwhile, leaves nothing to ask for.
  useEffect(() => holdVoice(close), [close])
  useEffect(() => {
    if (settings.isOff) close()
  }, [settings.isOff, close])
  const { abort } = voice
  const stop = useCallback(() => {
    abort()
    close()
  }, [abort, close])
  const press = (): void => {
    if (settings.isOff) void navigate({ to: '/settings', search: { item: 'look' } })
    else voice.press()
  }
  const agree = (): void => {
    close()
    // Voice turned off in another tab since it was asked stays off.
    if (mayListen(false) === 'off') return
    agreeToSend()
    // As any press: whether it may listen is looked at again before it starts.
    voice.press()
  }
  return { recognition, choices, voice, press, question: { isOpen: isAsking, onClose: close, onAgree: agree }, stop }
}
