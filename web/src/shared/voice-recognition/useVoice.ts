import { useCallback, useEffect, useRef, useState } from 'react'
import { holdVoice } from '@/shared/voice'
import { isOnDevice, mayListen, onVoiceSettings, problemOf, wordsOf, type Recognition, type RecognitionClass, type VoiceLanguage, type VoiceProblem } from '@/shared/voice-settings'

export type VoiceState = 'idle' | 'starting' | 'listening'

interface Options {
  /** The browser's recognition; none where it has none, and then nothing here does anything. */
  recognition: RecognitionClass | undefined
  language: VoiceLanguage
  /** The browser sends the audio away and the owner has not agreed to that: nothing is listened to, and this asks. */
  onNeedsAgreement: () => void
  /** Words the browser finished, as it heard them. They are for the field and nowhere else. */
  onWords: (words: string) => void
}

export interface Voice {
  state: VoiceState
  /** What the browser still guesses at: shown, never kept in a draft and never sent. */
  interim: string
  problem: VoiceProblem | undefined
  /** Starts listening, or stops it when it is listening. */
  press: () => void
  /** Stops at once and drops what was not finished: for a send, a hidden page, another language and leaving the page. */
  abort: () => void
}

/**
 * One listening at a time, started only by a press. What it hears is handed to `onWords`, which is all it does: it signs nothing and sends nothing.
 * It stops when the page is hidden, and drops what it has when the page is left.
 */
export function useVoice({ recognition, language, onNeedsAgreement, onWords }: Options): Voice {
  const [state, setState] = useState<VoiceState>('idle')
  const [interim, setInterim] = useState('') // stand-in-ok(device): what this browser's recognizer still guesses at, nothing before it listens
  const [problem, setProblem] = useState<VoiceProblem | undefined>(undefined)
  const current = useRef<Recognition | undefined>(undefined)
  /** Whether the audio of the one that runs stays on the device. */
  const isLocalNow = useRef(false)
  // A press that is still finding out whether the browser keeps the audio on the device is dropped by an abort.
  const pressCount = useRef(0)
  const onWordsRef = useRef(onWords)
  onWordsRef.current = onWords
  const onNeedsAgreementRef = useRef(onNeedsAgreement)
  onNeedsAgreementRef.current = onNeedsAgreement

  const abort = useCallback(() => {
    pressCount.current += 1
    const running = current.current
    current.current = undefined
    if (running !== undefined) {
      running.onresult = null
      running.onerror = null
      running.onend = null
      running.abort()
    }
    setState('idle')
    setInterim('')
  }, [])

  const begin = useCallback(
    (isLocal: boolean) => {
      if (recognition === undefined) return
      const listening = new recognition()
      listening.lang = language
      listening.continuous = true
      listening.interimResults = true
      if (isLocal) listening.processLocally = true
      listening.onresult = (event) => {
        if (current.current !== listening) return
        const heard = wordsOf(event)
        setInterim(heard.interim)
        if (heard.final.trim() !== '') onWordsRef.current(heard.final)
      }
      listening.onerror = (event) => {
        if (current.current === listening) setProblem(problemOf(event.error))
      }
      listening.onend = () => {
        if (current.current !== listening) return
        current.current = undefined
        setState('idle')
        setInterim('')
      }
      current.current = listening
      isLocalNow.current = isLocal
      setProblem(undefined)
      setState('listening')
      try {
        listening.start()
      } catch {
        current.current = undefined
        setState('idle')
        setProblem('failed')
      }
    },
    [recognition, language],
  )

  const press = useCallback(() => {
    if (current.current !== undefined) {
      current.current.stop()
      return
    }
    if (recognition === undefined || state === 'starting') return
    const mine = pressCount.current + 1
    pressCount.current = mine
    setState('starting')
    setProblem(undefined)
    void isOnDevice(recognition, language).then((isLocal) => {
      if (pressCount.current !== mine) return
      // Read as it stands at this moment, not as it stood at the press: voice may have been turned off meanwhile, here or in another tab.
      const answer = mayListen(isLocal)
      if (answer === 'listen') return begin(isLocal)
      setState('idle')
      if (answer === 'ask') onNeedsAgreementRef.current()
    })
  }, [state, recognition, language, begin])

  // Voice turned off, or the agreement gone while the audio is being sent away: nothing goes on listening, and a press that waits starts nothing.
  useEffect(
    () =>
      onVoiceSettings(() => {
        const isAway = current.current !== undefined && !isLocalNow.current
        if (mayListen(!isAway) !== 'listen') abort()
      }),
    [abort],
  )

  // Another language is another recognition, and may keep the audio elsewhere: the one running is dropped, and the page asks again where it must.
  const lastLanguage = useRef(language)
  useEffect(() => {
    if (lastLanguage.current === language) return
    lastLanguage.current = language
    abort()
  }, [language, abort])

  // Nothing listens on a page nobody sees: the browser's key has no one present to check, and the words would go to a field nobody reads.
  useEffect(() => {
    const onVisibility = (): void => {
      if (document.visibilityState === 'hidden') current.current?.stop()
    }
    document.addEventListener('visibilitychange', onVisibility)
    window.addEventListener('pagehide', abort)
    const release = holdVoice(abort)
    return () => {
      release()
      document.removeEventListener('visibilitychange', onVisibility)
      window.removeEventListener('pagehide', abort)
      abort()
    }
  }, [abort])

  return { state, interim, problem, press, abort }
}
