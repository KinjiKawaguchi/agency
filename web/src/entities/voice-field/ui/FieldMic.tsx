import { useEffect } from 'react'
import { useI18n } from '@/i18n'
import { IconButton } from '@/icons/IconButton'
import { useToast } from '@/shared/Toasts'
import { VoiceQuestion } from '@/shared/voice-consent'
import type { VoiceLanguage } from '@/shared/voice-recognition'
import { useComposerVoice } from '../model/useComposerVoice'
import './voiceField.css'
import '@/i18n/areas/talk'

interface FieldMicProps {
  /** What the field is for: when it changes, listening stops. */
  place: string
  /** Words the browser finished, with the language they were spoken in: for the field and nowhere else. */
  onWords: (spoken: string, language: VoiceLanguage) => void
  /** What the browser still guesses at, for the owner to preview in the field. */
  onInterim: (interim: string, language: VoiceLanguage) => void
}

/**
 * Talk's microphone for a field: talk's composer, and the inbox's fields, which load it lazily. Nothing
 * where the browser has no speech recognition. It signs and sends nothing: a send on the desk stops it first (`stopListening`).
 */
export default function FieldMic({ place, onWords, onInterim }: FieldMicProps) {
  const { t } = useI18n()
  const toast = useToast()
  const { recognition, choices, voice, press, question, stop } = useComposerVoice(onWords)
  useEffect(() => stop, [place, stop])
  useEffect(() => onInterim(voice.interim, choices.language), [voice.interim, choices.language, onInterim])
  // Why voice did not work is told as a notice, not under the field: typing goes on as it was.
  useEffect(() => {
    if (voice.problem !== undefined) toast(t.talk.voice.problems[voice.problem], 'error')
  }, [voice.problem, toast, t])
  if (recognition === undefined) return null
  return (
    <>
      <IconButton icon="mic" {...(choices.settings.isOff ? { label: t.talk.voice.offTitle } : {})} className={voice.state === 'listening' ? 'is-listening' : ''} aria-pressed={voice.state === 'listening'} disabled={voice.state === 'starting'} onClick={press} />
      <VoiceQuestion {...question} />
    </>
  )
}
