import '@/i18n/areas/talk'
import '@/i18n/areas/chatState'
import { Link } from '@tanstack/react-router'
import { useEffect, useState } from 'react'
import { useComposerVoice } from '@/entities/voice-field'
import { useI18n } from '@/i18n'
import { IconButton } from '@/icons/IconButton'
import { DecideSheet } from '@/shared/sheet'
import { plainLook, PlainButton } from '@/shared/ui/plain-button'
import type { VoiceLanguage } from '@/shared/voice-recognition'
import { DockNotice } from './DockNotice'

export function useDictation(place: string, onWords: (words: string, language: VoiceLanguage) => void) {
  const [question, ask] = useState<{ place: string; language: VoiceLanguage }>()
  const [accepted, agree] = useState<typeof question>()
  const { voice, recognition, choices, press } = useComposerVoice(onWords, () => ask({ place, language: choices.language }))
  const { language, settings } = choices
  useEffect(() => voice.abort, [place, voice.abort])
  useEffect(() => {
    if (accepted === undefined) return
    agree(undefined)
    if (place === accepted.place && language === accepted.language && !settings.isOff && settings.agreedToSend.includes(language)) press()
  }, [accepted, place, language, settings, press])
  const allow = () => {
    if (question === undefined || question.language !== language || question.place !== place || settings.isOff) return
    choices.agreeToSend(language)
    ask(undefined)
    agree(question)
  }
  const isAsking = question?.place === place && question.language === language && !settings.isOff
  return { voice, press, language, isAvailable: recognition !== undefined, isOff: settings.isOff, isAsking, allow, close: () => ask(undefined) }
}

type Dictation = ReturnType<typeof useDictation>

export function Microphone({ voice, press, isOff, isAvailable }: Dictation) {
  const { t } = useI18n()
  if (!isAvailable) return null
  if (voice.state !== 'listening') {
    return <IconButton icon="mic" label={isOff ? t.talk.voice.offTitle : t.icons.words.mic} aria-pressed={false} disabled={voice.state === 'starting'} onClick={press} />
  }
  return (
    <button type="button" className="icon-button is-listening" aria-label={t.icons.words.mic} title={t.icons.words.mic} aria-pressed onClick={press}>
      <span className="talk-bars" aria-hidden="true"><i /><i /><i /><i /><i /></span>
    </button>
  )
}

export function VoiceNotice({ voice, press, language, isAsking, close, allow }: Dictation) {
  const { t } = useI18n()
  const words = t.chatState
  if (isAsking) return (
    <DecideSheet title={words.ask} onClose={close} hasCloseWord={false}>
      <p>{words.speech}</p>
      <p>{words.languages[language]}</p>
      <div className="talk-actions">
        <PlainButton look="outline" onClick={close} data-autofocus>{words.cancel}</PlainButton>
        <PlainButton look="primary" onClick={allow}>{words.agree}</PlainButton>
      </div>
    </DecideSheet>
  )
  const problem = voice.problem
  if (problem === undefined) return null
  return (
    <DockNotice what={words.problems[problem]} why={t.talk.voice.problems[problem]} isTrouble>
      {problem === 'network' || problem === 'failed' ? <PlainButton look="outline" onClick={press}>{words.speakAgain}</PlainButton> : null}
      {problem === 'language' ? <Link className={plainLook('outline')} to="/settings" search={{ item: 'look' }}>{words.changeLanguage}</Link> : null}
    </DockNotice>
  )
}
