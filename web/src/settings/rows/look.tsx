import { useI18n } from '../../i18n'
import { LOCALES, LOCALE_NAMES, isLocale } from '../../i18n/locale'
import { THEMES, useTheme } from '../../theme/useTheme'
import { alwaysOffered, type SettingsRow } from '../row'
import '../../i18n/areas/settingsScreen'

function Value() {
  const { t, locale } = useI18n()
  const { theme } = useTheme()
  const names = { auto: t.settings.themeAuto, light: t.settings.themeLight, dark: t.settings.themeDark }
  return <>{`${names[theme]} · ${LOCALE_NAMES[locale]}`}</>
}

function Detail() {
  const { t, locale, setLocale } = useI18n()
  const { theme, setTheme } = useTheme()
  const text = t.settingsScreen.look
  const names = { auto: t.settings.themeAuto, light: t.settings.themeLight, dark: t.settings.themeDark }
  return (
    <section className="device-card">
      <div className="settings-line">
        <span>{text.theme}</span>
        <span className="settings-seg" role="group" aria-label={text.theme}>
          {THEMES.map((one) => (
            <button key={one} type="button" aria-pressed={theme === one} onClick={() => setTheme(one)}>
              {names[one]}
            </button>
          ))}
        </span>
      </div>
      <div className="settings-line">
        <span>{text.language}</span>
        <span className="settings-seg" role="group" aria-label={text.language}>
          {LOCALES.map((one) => (
            <button key={one} type="button" aria-pressed={locale === one} onClick={() => isLocale(one) && setLocale(one)}>
              {LOCALE_NAMES[one]}
            </button>
          ))}
        </span>
      </div>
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
