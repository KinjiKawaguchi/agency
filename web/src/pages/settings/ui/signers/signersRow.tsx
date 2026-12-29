import { useApi } from '@/api/context'
import { devicesQuery } from '@/api/queries'
import { errorOf } from '@/reading/reading'
import { useRead } from '@/reading/useRead'
import { alwaysOffered, ReadFailed, useReadAgain } from '@/widgets/page-rows'
import type { SettingsRow } from '../../model/row'
import { onDemand, OnDemandPart } from '@/shared/lib/loading'
import { WaitingRows } from '../parts/WaitingRows'
import '@/i18n/areas/devicesPage'
import '@/i18n/areas/settingsScreen'
import '@/i18n/areas/settingsSigners'

const signers = onDemand(async () => (await import('./SignersSection')).SignersSection)

/** The list is read by the part that draws it too (the same query, so once); a failure of it is the row's own, with a way to read it again. */
function Detail() {
  const devices = useRead(devicesQuery(useApi()))
  const readAgain = useReadAgain(['devices'])
  if (devices.status === 'unreadable') return <ReadFailed error={errorOf(devices.failures)} onRetry={readAgain} />
  return (
    <OnDemandPart source={signers} shape={<WaitingRows count={3} />}>
      {(SignersSection) => <SignersSection />}
    </OnDemandPart>
  )
}

/** The page the approvals wait on. */
export const SIGNERS_ID = 'browsers'

export const signersRow: SettingsRow = {
  id: SIGNERS_ID,
  icon: 'devices',
  title: (t) => t.settingsScreen.rows.browsers,
  short: (t) => t.settingsSigners.short,
  useOffer: alwaysOffered,
  Detail,
}
