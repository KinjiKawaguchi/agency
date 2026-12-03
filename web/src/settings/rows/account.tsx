import { useQuery } from '@tanstack/react-query'
import { useApi } from '../../api/context'
import { meQuery } from '../../api/queries'
import { SIGN_OUT_PATH } from '../../claim/signOut'
import { useI18n } from '../../i18n'
import { Face } from '../../people/Face'
import { Skeleton } from '../../shared/Skeleton'
import { alwaysOffered, type SettingsRow } from '../row'
import '../../i18n/areas/core'
import '../../i18n/areas/settingsScreen'

/** The account's name as the node gives it: a bar while it is read, and nothing where it could not be (never a word in its place). */
function useAccountName(): { label: string | undefined; isLoading: boolean } {
  const me = useQuery(meQuery(useApi()))
  return { label: me.data?.account.label, isLoading: me.isPending }
}

/** The account's face, a small mark of the row: the name beside it says whose it is. */
function Lead() {
  const { label } = useAccountName()
  return label === undefined ? <span className="settings-account-face" aria-hidden="true" /> : <span className="settings-account-face" aria-hidden="true"><Face label={label} kind="human" size="sm" /></span>
}

/** The name at the end of the row, set after the row's own name with a comma for a screen reader (「アカウント、名前」). */
function Value() {
  const { locale } = useI18n()
  const { label, isLoading } = useAccountName()
  if (isLoading) return <Skeleton kind="short" />
  return label === undefined ? null : (
    <>
      <span className="sr-only">{locale === 'ja' ? '、' : ','}</span>
      {locale === 'ja' ? null : ' '}
      {label}
    </>
  )
}

function Detail() {
  const { t } = useI18n()
  const { label, isLoading } = useAccountName()
  return (
    <section className="device-card settings-account-detail">
      {isLoading ? <Skeleton kind="short" /> : label === undefined ? null : <p className="settings-account-name">{label}</p>}
      <a className="btn" href={SIGN_OUT_PATH}>
        {t.claim.signOut}
      </a>
    </section>
  )
}

export const accountRow: SettingsRow = {
  id: 'account',
  group: 'account',
  title: (t) => t.settingsScreen.rows.account,
  useOffer: alwaysOffered,
  Lead,
  Value,
  Detail,
}
