import { useI18n } from '@/i18n'
import { LOCALE_NAMES, type Locale } from '@/i18n/locale'
import { THEMES, useTheme } from '@/theme/useTheme'
import { Section } from '../parts/Section'
import { ChoiceRow } from './ChoiceRow'
import '@/i18n/areas/settingsLook'

const INTERFACE_LANGUAGES = ['ja', 'en'] as const satisfies readonly Locale[]

export function DisplaySection() {
  const { t, locale, setLocale } = useI18n()
  const { theme, setTheme } = useTheme()
  const text = t.settingsLook
  return (
    <Section title={text.display} icon="display">
      <ChoiceRow label={text.theme} options={THEMES.map((value) => ({ value, word: text.themes[value] }))} value={theme} onChange={setTheme} />
      <ChoiceRow label={t.settings.language} options={INTERFACE_LANGUAGES.map((value) => ({ value, word: LOCALE_NAMES[value] }))} value={locale} onChange={setLocale} />
    </Section>
  )
}
