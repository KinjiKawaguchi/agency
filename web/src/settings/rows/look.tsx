import { useI18n } from '../../i18n'
import { LOCALES, LOCALE_NAMES } from '../../i18n/locale'
import { TRIALS, useIsTrying, useTrial } from '../../shared/lib/trials'
import { Choice } from '../../shared/ui/choice'
import { THEMES, useTheme } from '../../theme/useTheme'
import { alwaysOffered, type SettingsRow } from '../row'
import '../../i18n/areas/settingsScreen'

function Value() {
  const { t, locale } = useI18n()
  const { theme } = useTheme()
  const names = { auto: t.settings.themeAuto, light: t.settings.themeLight, dark: t.settings.themeDark }
  return <>{`${names[theme]} · ${LOCALE_NAMES[locale]}`}</>
}

/** Only for who opened the settings with `?trials=on`: the look of the choices of the app, tried where they stand. */
function ChoiceTrial() {
  const { t } = useI18n()
  const { look, setLook } = useTrial('choice')
  const text = t.settingsScreen.trial
  return (
    <label className="settings-line">
      <span>{text.choice}</span>
      <select value={look} onChange={(event) => setLook(TRIALS.choice.find((one) => one === event.target.value) ?? TRIALS.choice[0])}>
        {TRIALS.choice.map((one) => (
          <option key={one} value={one}>
            {text.choiceLooks[one]}
          </option>
        ))}
      </select>
    </label>
  )
}

function Detail() {
  const { t, locale, setLocale } = useI18n()
  const { theme, setTheme } = useTheme()
  const isTrying = useIsTrying()
  const text = t.settings
  const names = { auto: t.settings.themeAuto, light: t.settings.themeLight, dark: t.settings.themeDark }
  return (
    <section className="device-card">
      <div className="settings-line">
        <span>{text.theme}</span>
        <Choice label={text.theme} options={THEMES.map((value) => ({ value, word: names[value] }))} value={theme} onChange={setTheme} />
      </div>
      <div className="settings-line">
        <span>{text.language}</span>
        <Choice label={text.language} options={LOCALES.map((value) => ({ value, word: LOCALE_NAMES[value] }))} value={locale} onChange={setLocale} />
      </div>
      {isTrying ? <ChoiceTrial /> : null}
    </section>
  )
}

export const lookRow: SettingsRow = {
  id: 'look',
  group: 'look',
  title: (t) => t.settingsScreen.rows.look,
  about: (t) => t.settingsScreen.about.look,
  useOffer: alwaysOffered,
  Value,
  Detail,
}
