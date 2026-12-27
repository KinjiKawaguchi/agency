import type { StepOptions } from '@/shared/lib/steps'
import { useApi } from '@/api/context'
import { useThisDeviceId } from '@/device/useThisDeviceId'
import { useStanding } from '@/guest/useStanding'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { useWebPush } from '@/pwa/useWebPush'
import { useWebPushBrowser } from '@/pwa/WebPushBrowserContext'
import { useMediaQuery } from '@/shared/useMediaQuery'
import { RowList } from './RowList'
import { ROWS } from './rows'
import { useOffers } from '../model/useOffers'
import '@/device/device.css'
import '@/i18n/areas/deviceCustody'
import '@/i18n/areas/devicesPage'
import '@/i18n/areas/settingsScreen'
import '@/shared/ui/theme.css'
import './settings.css'

interface SettingsPageProps {
  /** The org the address names, if any: where the rows that show one org begin. */
  org?: string | undefined
  /** The open row's id, kept in the address so that a link opens the same row. */
  selected: string | undefined
  /** Opens a row, or none: back to the list. */
  onSelect: (row: string | undefined, options?: StepOptions) => void
}

/** Below this width the settings are a list, and a row opened from it is a screen of its own. */
const PHONE = '(max-width: 719px)'

export function SettingsPage({ org, selected, onSelect }: SettingsPageProps) {
  const { t } = useI18n()
  const text = t.settingsScreen
  const api = useApi()
  const standing = useStanding()
  const isPhone = useMediaQuery(PHONE)
  // One reading of Web Push in this browser for the row that shows it and the cards that speak of it.
  const webPush = useWebPush(api, useWebPushBrowser(), useThisDeviceId())
  const context = { isMember: standing.status === 'member', org, webPush }
  const rows = useOffers(ROWS, context)
  const requested = rows.find((row) => row.id === selected)
  // Side by side a row is always open; on a phone the list is the first screen.
  // The account's row is a way to its own pane; what is open beside the list is the first of the groups.
  const open = requested ?? (isPhone ? undefined : (rows.find((row) => row.group !== 'account') ?? rows[0]))

  return (
    <div className="settings" data-screen={isPhone ? (requested === undefined ? 'list' : 'detail') : undefined}>
      <section className="settings-list pane-scroll" aria-labelledby="settings-title">
        <h1 id="settings-title" className="page-title">
          {text.title}
        </h1>
        <RowList rows={rows} context={context} open={open?.id} isLoading={standing.status === 'loading'} onSelect={(row) => onSelect(row, { isStep: isPhone })} />
      </section>
      {open === undefined ? null : (
        <article className="settings-detail pane-scroll" aria-labelledby="settings-detail-title">
          {isPhone ? (
            <button type="button" className="settings-back" onClick={() => onSelect(undefined)}>
              <span aria-hidden="true">‹ </span>
              {text.back}
            </button>
          ) : null}
          <header>
            <h2 id="settings-detail-title">
              <Icon name={open.icon} />
              {open.title(t)}
            </h2>
            {open.about === undefined ? null : <p className="muted">{open.about(t)}</p>}
          </header>
          <open.Detail context={context} />
        </article>
      )}
    </div>
  )
}
