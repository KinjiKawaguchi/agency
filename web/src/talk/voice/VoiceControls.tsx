import { useI18n } from '../../i18n'
import { VOICE_LANGUAGES, isVoiceLanguage } from './recognizer'
import type { VoiceChoices } from './settings'
import type { Voice } from './useVoice'
import '../../i18n/areas/talk'

/**
 * The microphone beside a field, and what the owner needs to know to use it: the language, that listening is on and what is still being guessed at, where the
 * audio goes when this browser sends it away (asked before the first time, and again for another language that goes away), and why it did not work. With
 * voice turned off there is no microphone, only the way to turn it on again.
 */
export function VoiceControls({ voice, choices }: { voice: Voice; choices: VoiceChoices }) {
  const { t } = useI18n()
  const words = t.talk.voice
  if (choices.settings.isOff) {
    return (
      <div className="talk-voice">
        <button className="btn talk-voice-link" type="button" onClick={() => choices.setOff(false)}>
          {words.turnOn}
        </button>
      </div>
    )
  }
  const isListening = voice.state === 'listening'
  return (
    <div className="talk-voice">
      <div className="talk-voice-row">
        <button className="btn" type="button" aria-pressed={isListening} disabled={voice.state === 'starting'} onClick={voice.press}>
          {isListening ? words.stop : words.start}
        </button>
        <select
          aria-label={words.language}
          value={choices.language}
          onChange={(event) => {
            if (isVoiceLanguage(event.target.value)) choices.setLanguage(event.target.value)
          }}
        >
          {VOICE_LANGUAGES.map((language) => (
            <option key={language} value={language}>{words.languages[language]}</option>
          ))}
        </select>
        <button
          className="btn talk-voice-link"
          type="button"
          onClick={() => {
            voice.abort()
            choices.setOff(true)
          }}
        >
          {words.turnOff}
        </button>
      </div>
      {isListening ? <p className="muted talk-voice-status" role="status">{words.listening}</p> : null}
      {voice.interim === '' ? null : <p className="talk-interim" aria-live="polite">{voice.interim}</p>}
      {voice.isAsking ? (
        <div className="talk-voice-note" role="note">
          <p>{words.note}</p>
          <div className="talk-voice-row">
            <button className="btn primary" type="button" onClick={voice.agree}>{words.agree}</button>
            <button className="btn" type="button" onClick={voice.abort}>{words.notNow}</button>
          </div>
        </div>
      ) : null}
      {voice.problem === undefined ? null : <p className="talk-problem" role="alert">{words.problems[voice.problem]}</p>}
    </div>
  )
}
