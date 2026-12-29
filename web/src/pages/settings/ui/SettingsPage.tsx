import type { ReactNode } from 'react'
import type { StepOptions } from '@/shared/lib/steps'
import { useApi } from '@/api/context'
import { useThisDeviceId } from '@/device/useThisDeviceId'
import { useStanding } from '@/guest/useStanding'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { useWebPush } from '@/pwa/useWebPush'
import { useWebPushBrowser } from '@/pwa/WebPushBrowserContext'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { PlainButton } from '@/shared/ui/plain-button'
import { useSidebar } from '@/shared/ui/sidebar'
import { useMediaQuery } from '@/shared/useMediaQuery'
import { OpenPage, RowList, useOffers } from '@/widgets/page-rows'
import type { Approvals } from '../model/row'
import { openRowOf, ROWS } from './rows'
import { SIGNERS_ID } from './signers/signersRow'
import '@/device/device.css'
import '@/i18n/areas/deviceCustody'
import '@/i18n/areas/devicesPage'
import '@/i18n/areas/settingsScreen'
import '@/shared/ui/theme.css'
import './settings.css'

export { SettingsMenu } from './SettingsMenu'

interface SettingsPageProps {
  /** The org the address names, if any: where the pages that show one org begin. */
  org?: string | undefined
  /** The open page's id, kept in the address so that a link opens the same page. */
  selected: string | undefined
  /** What waits for this browser to approve it, as the entry of the settings counts it; nothing while that is not known. */
  approvals: Approvals | undefined
  /** The viewer's own menu, for the head of the list on a phone, where the main menu has no room for it. */
  account: ReactNode
  /** Opens a page, or none: back to the list. */
  onSelect: (row: string | undefined, options?: StepOptions) => void
}

/** Below this width the settings are a list, and a page opened from it is a screen of its own. */
const PHONE = '(max-width: 719px)'

/** The settings: one page at a time. The main menu lists the pages while it is open; folded, the list stands beside the page, and on a phone it is a screen of its own. */
export function SettingsPage({ org, selected, approvals, account, onSelect }: SettingsPageProps) {
  const { t } = useI18n()
  const text = t.settingsScreen
  const api = useApi()
  const standing = useStanding()
  const isPhone = useMediaQuery(PHONE)
  const isInMenu = useSidebar().state === 'expanded' && !isPhone
  // One reading of Web Push in this browser for the page that shows it and the cards that speak of it.
  const webPush = useWebPush(api, useWebPushBrowser(), useThisDeviceId())
  const context = { isMember: standing.status === 'member', org, webPush }
  const rows = useOffers(ROWS, context)
  const requested = rows.find((row) => row.id === selected)
  // On a phone the list is the first screen; elsewhere a page is always open.
  const open = isPhone ? requested : openRowOf(rows, selected, standing.status !== 'loading')

  return (
    <div className="settings" data-screen={isPhone ? (requested === undefined ? 'list' : 'detail') : undefined} data-in-menu={isInMenu || undefined}>
      <section className="settings-list pane-scroll" aria-labelledby="settings-title">
        <header>
          <h1 id="settings-title">
            <Icon name="settings" />
            {text.title}
          </h1>
          {isPhone ? account : null}
        </header>
        {isInMenu ? null : (
          <RowList
            rows={rows}
            open={open?.id}
            isLoading={standing.status === 'loading'}
            marks={approvals === undefined ? [] : [{ id: SIGNERS_ID, ...approvals }]}
            onSelect={(row) => onSelect(row, { isStep: isPhone })}
          />
        )}
      </section>
      {open === undefined ? (
        isPhone ? null : (
          <Loading>
            <Skeleton kind="title" />
            <Skeleton />
          </Loading>
        )
      ) : (
        <OpenPage
          key={open.id}
          row={open}
          context={context}
          back={
            isPhone ? (
              <PlainButton look="back" className="settings-back" onClick={() => onSelect(undefined)}>
                <Icon name="back" />
                {text.back}
              </PlainButton>
            ) : null
          }
        />
      )}
    </div>
  )
}
