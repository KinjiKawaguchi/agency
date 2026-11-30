import { useConfirmBefore } from '../../desk/confirmBefore'
import { ConfirmBeforeCard } from '../../desk/ConfirmBeforeCard'
import { useI18n } from '../../i18n'
import { alwaysOffered, type SettingsRow } from '../row'
import '../../i18n/areas/settingsScreen'

function Value() {
  const { t } = useI18n()
  const isOn = useConfirmBefore()
  return <>{isOn ? t.desk.inbox.settings.on : t.desk.inbox.settings.off}</>
}

export const confirmRow: SettingsRow = {
  id: 'confirm',
  group: 'security',
  title: (t) => t.desk.inbox.settings.title,
  about: (t) => t.settingsScreen.about.confirm,
  useOffer: alwaysOffered,
  Value,
  Detail: ConfirmBeforeCard,
}
