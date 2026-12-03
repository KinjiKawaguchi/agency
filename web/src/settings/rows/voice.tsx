import { useEffect, useMemo, useState } from 'react'
import { useI18n } from '../../i18n'
import { isOnDevice, recognitionIn, VOICE_LANGUAGES, type RecognitionClass, type VoiceLanguage } from '../../talk/voice/recognizer'
import { useVoiceSettings } from '../../talk/voice/settings'
import { alwaysOffered, type SettingsRow } from '../row'
import '../../i18n/areas/settingsScreen'

/** Where this browser turns speech into text for a language: on the device, away at its maker's service, or still being found out. */
type Where = 'checking' | 'device' | 'away'

function useWhere(recognition: RecognitionClass | undefined, language: VoiceLanguage, isActive: boolean): Where {
  const [where, setWhere] = useState<{ language: VoiceLanguage; where: Where } | undefined>(undefined)
  useEffect(() => {
    if (recognition === undefined || !isActive) return
    let isCurrent = true
    void isOnDevice(recognition, language).then((isLocal) => {
      if (isCurrent) setWhere({ language, where: isLocal ? 'device' : 'away' })
    })
    return () => {
      isCurrent = false
    }
  }, [recognition, language, isActive])
  return where?.language === language ? where.where : 'checking'
}

function Value() {
  const { t, locale } = useI18n()
  const recognition = useMemo(() => recognitionIn(window), [])
  const { settings, language } = useVoiceSettings(locale)
  const text = t.settingsScreen
  if (recognition === undefined) return <>{text.values.unavailable}</>
  return <>{settings.isOff ? text.values.off : `${text.values.on} · ${text.voice.languages[language]}`}</>
}

function Detail() {
  const { t, locale } = useI18n()
  const text = t.settingsScreen.voice
  const recognition = useMemo(() => recognitionIn(window), [])
  const choices = useVoiceSettings(locale)
  const { settings, language } = choices
  const where = useWhere(recognition, language, !settings.isOff)
  if (recognition === undefined) {
    return (
      <section className="device-card">
        <p className="muted">{text.unavailable}</p>
      </section>
    )
  }
  const hasAgreed = settings.agreedToSend.includes(language)
  return (
    <section className="device-card">
      <label className="inbox-skip">
        <input type="checkbox" role="switch" checked={!settings.isOff} onChange={(event) => choices.setOff(!event.target.checked)} />
        <span>
          <strong>{text.use}</strong>
        </span>
      </label>
      {settings.isOff ? null : (
        <>
          <div className="settings-line">
            <span>{text.language}</span>
            <span className="settings-seg" role="group" aria-label={text.language}>
              {VOICE_LANGUAGES.map((one) => (
                <button key={one} type="button" aria-pressed={language === one} onClick={() => choices.setLanguage(one)}>
                  {text.languages[one]}
                </button>
              ))}
            </span>
          </div>
          {where === 'checking' ? <p className="muted">{text.checking}</p> : null}
          {where === 'device' ? <p className="muted">{text.onDevice}</p> : null}
          {where === 'away' ? (
            <div className="settings-consent">
              <p>{text.note}</p>
              {hasAgreed ? (
                <p className="muted">{text.agreed}</p>
              ) : (
                <button className="btn primary" type="button" onClick={() => choices.agreeToSend(language)}>
                  {text.agree}
                </button>
              )}
            </div>
          ) : null}
        </>
      )}
    </section>
  )
}

export const voiceRow: SettingsRow = {
  id: 'voice',
  group: 'input',
  title: (t) => t.settingsScreen.rows.voice,
  about: (t) => t.settingsScreen.about.voice,
  useOffer: alwaysOffered,
  Value,
  Detail,
}
