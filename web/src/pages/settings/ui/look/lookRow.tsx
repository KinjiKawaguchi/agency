import { useI18n } from '@/i18n'
import { LOCALE_NAMES } from '@/i18n/locale'
import { useTheme } from '@/theme/useTheme'
import { alwaysOffered, type SettingsRow } from '../../model/row'
import { DisplaySection } from './DisplaySection'
import { InboxSection } from './InboxSection'
import { InputSection } from './InputSection'
import '@/i18n/areas/settingsLook'

function Value() {
  const { t, locale } = useI18n()
  const { theme } = useTheme()
  return <>{`${t.settingsLook.themes[theme]} · ${LOCALE_NAMES[locale]}`}</>
}

/** What each holds is kept in this browser and takes effect at once, so there is nothing to save and nothing to wait for. */
function Detail() {
  return (
    <div>
      <DisplaySection />
      <InputSection />
      <InboxSection />
    </div>
  )
}

export const lookRow: SettingsRow = {
  id: 'look',
  icon: 'display',
  group: 'look',
  title: (t) => t.settingsLook.title,
  useOffer: alwaysOffered,
  Value,
  Detail,
}
