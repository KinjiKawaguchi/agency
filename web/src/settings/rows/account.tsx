import { useApi } from '../../api/context'
import { POLL_MS } from '../../api/queries'
import { useI18n } from '../../i18n'
import { Face } from '../../people/Face'
import { useRead } from '../../reading/useRead'
import { Skeleton } from '../../shared/Skeleton'
import { useSignOut } from '../../signout/useSignOut'
import { alwaysOffered, type SettingsRow } from '../row'
import '../../i18n/areas/core'
import '../../i18n/areas/settingsScreen'

/** The account's name as the node gives it: a bar while it is read, and nothing where it could not be (never a word in its place). */
function useAccountName(): { label: string | undefined; isLoading: boolean } {
  const api = useApi()
  // The same read as `meQuery` (one entry of the cache), through the reading type.
  const reading = useRead({ queryKey: ['me'], queryFn: () => api.me(), refetchInterval: POLL_MS })
  // Stryker disable next-line all: the settings list is drawn only once the viewer's standing (the same read of the viewer) has been answered, so the row is never seen while this is read; the bar is what the row says if that order ever changes
  return { label: reading.status === 'complete' ? reading.value.account.label : undefined, isLoading: reading.status === 'loading' }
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
  // Where the node says a person signs out; nothing where it says there is none.
  const signOut = useSignOut(true)
  return (
    <section className="device-card settings-account-detail">
      {isLoading ? <Skeleton kind="short" /> : label === undefined ? null : <p className="settings-account-name">{label}</p>}
      {signOut.status === 'at' ? (
        <a className="btn" href={signOut.href}>
          {t.claim.signOut}
        </a>
      ) : null}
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
