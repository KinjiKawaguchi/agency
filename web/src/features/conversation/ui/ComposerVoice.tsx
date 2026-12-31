import '@/i18n/areas/talk'
import '@/i18n/areas/chatState'
import { createPortal } from 'react-dom'
import { Link } from '@tanstack/react-router'
import { useEffect } from 'react'
import { MicButton, useComposerVoice } from '@/entities/voice-field'
import { useI18n } from '@/i18n'
import { VoiceQuestion } from '@/shared/voice-consent'
import { plainLook, PlainButton } from '@/shared/ui/plain-button'
import type { VoiceLanguage } from '@/shared/voice-recognition'
import { DockNotice } from './DockNotice'

function useDictation(place: string, onWords: (words: string, language: VoiceLanguage) => void) {
  const { voice, recognition, choices, press, question, stop } = useComposerVoice(onWords)
  useEffect(() => stop, [place, stop])
  return { voice, press, language: choices.language, isAvailable: recognition !== undefined, isOff: choices.settings.isOff, question }
}

type Dictation = ReturnType<typeof useDictation>

function Microphone({ voice, press, isOff, isAvailable }: Dictation) {
  const { t } = useI18n()
  if (!isAvailable) return null
  const label = voice.state === 'listening' ? t.chatState.stopVoice : isOff ? t.talk.voice.offTitle : t.icons.words.mic
  return <MicButton state={voice.state} label={label} onPress={press} />
}

function VoiceNotice({ voice, press, question }: Dictation) {
  const { t } = useI18n()
  const words = t.chatState
  if (question.isOpen) return <VoiceQuestion {...question} />
  const problem = voice.problem
  if (problem === undefined) return null
  return (
    <DockNotice what={words.problems[problem]} why={t.talk.voice.problems[problem]} isTrouble>
      {problem === 'network' || problem === 'failed' ? <PlainButton look="outline" onClick={press}>{words.speakAgain}</PlainButton> : null}
      {problem === 'language' ? <Link className={plainLook('outline')} to="/settings" search={{ item: 'look' }}>{words.changeLanguage}</Link> : null}
    </DockNotice>
  )
}

export interface VoicePreview {
  interim: string
  language: VoiceLanguage
  listening: boolean
}

interface ComposerVoiceProps {
  place: string
  onWords: (words: string, language: VoiceLanguage) => void
  onInterim: (preview: VoicePreview) => void
  notice: HTMLElement | null
}

/** Keep the field mounted while speech recognition loads. Its notices belong above the field, outside the row of controls. */
export default function ComposerVoice({ place, onWords, onInterim, notice }: ComposerVoiceProps) {
  const dictation = useDictation(place, onWords)
  const { voice: { interim, state }, language } = dictation
  useEffect(() => onInterim({ interim, language, listening: state === 'listening' }), [interim, language, state, onInterim])
  return (
    <>
      <Microphone {...dictation} />
      {notice === null ? null : createPortal(<VoiceNotice {...dictation} />, notice)}
    </>
  )
}
