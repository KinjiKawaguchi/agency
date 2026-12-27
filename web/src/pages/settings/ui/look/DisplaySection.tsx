import { useI18n } from '@/i18n'
import { LOCALES, LOCALE_NAMES } from '@/i18n/locale'
import { TRIALS, useIsTrying, useTrial } from '@/shared/lib/trials'
import { Item, ItemActions, ItemContent, ItemTitle } from '@/shared/ui/item'
import { THEMES, useTheme } from '@/theme/useTheme'
import { Section } from '../parts/Section'
import { ChoiceRow } from './ChoiceRow'
import '@/i18n/areas/settingsLook'
import '@/i18n/areas/settingsScreen'

/** Only for who opened the settings with `?trials=on`: the look of the choices of the app, tried where they stand. */
function ChoiceTrial() {
  const { t } = useI18n()
  const { look, setLook } = useTrial('choice')
  const text = t.settingsScreen.trial
  return (
    <Item>
      <ItemContent>
        <ItemTitle>{text.choice}</ItemTitle>
      </ItemContent>
      <ItemActions>
        <select aria-label={text.choice} value={look} onChange={(event) => setLook(TRIALS.choice.find((one) => one === event.target.value) ?? TRIALS.choice[0])}>
          {TRIALS.choice.map((one) => (
            <option key={one} value={one}>
              {text.choiceLooks[one]}
            </option>
          ))}
        </select>
      </ItemActions>
    </Item>
  )
}

export function DisplaySection() {
  const { t, locale, setLocale } = useI18n()
  const { theme, setTheme } = useTheme()
  const isTrying = useIsTrying()
  const text = t.settingsLook
  return (
    <Section title={text.display} icon="display">
      <ChoiceRow label={text.theme} options={THEMES.map((value) => ({ value, word: text.themes[value] }))} value={theme} onChange={setTheme} />
      <ChoiceRow label={t.settings.language} options={LOCALES.map((value) => ({ value, word: LOCALE_NAMES[value] }))} value={locale} onChange={setLocale} />
      {isTrying ? <ChoiceTrial /> : null}
    </Section>
  )
}
