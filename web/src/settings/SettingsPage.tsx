import { useQuery } from '@tanstack/react-query'
import type { ReactNode } from 'react'
import type { StepOptions } from '../app/steps'
import { useApi } from '../api/context'
import { devicesQuery, meQuery } from '../api/queries'
import { useConfirmBefore } from '../desk/confirmBefore'
import { ConfirmBeforeCard } from '../desk/ConfirmBeforeCard'
import { BrowsersSettings } from '../device/DevicesPage'
import { useThisDeviceId } from '../device/useThisDeviceId'
import { useStanding } from '../guest/useStanding'
import { useI18n } from '../i18n'
import { LOCALES, LOCALE_NAMES, isLocale } from '../i18n/locale'
import { HomeNodesCard } from '../nodes/HomeNodesCard'
import { DestinationsCard } from '../notifications/DestinationsCard'
import { OsNoticesCard } from '../notifications/OsNoticesCard'
import { InstallCard } from '../pwa/InstallCard'
import { useWebPush } from '../pwa/useWebPush'
import { useWebPushBrowser } from '../pwa/WebPushBrowserContext'
import { Skeleton } from '../shared/Skeleton'
import { useMediaQuery } from '../shared/useMediaQuery'
import { THEMES, useTheme } from '../theme/useTheme'
import { GROUPS, isRowId, rowsFor, type RowId } from './rows'
import '../device/device.css'
import '../i18n/areas/deviceCustody'
import '../i18n/areas/devicesPage'
import '../i18n/areas/settingsScreen'
import './settings.css'

interface SettingsPageProps {
  /** The open row's id, kept in the address so that a link opens the same row. */
  selected: string | undefined
  /** Opens a row, or none: back to the list. */
  onSelect: (row: RowId | undefined, options?: StepOptions) => void
}

/** Below this width the settings are a list, and a row opened from it is a screen of its own. */
const PHONE = '(max-width: 719px)'

function LookSettings() {
  const { t, locale, setLocale } = useI18n()
  const { theme, setTheme } = useTheme()
  const text = t.settingsScreen.look
  const themeNames = { auto: t.settings.themeAuto, light: t.settings.themeLight, dark: t.settings.themeDark }
  return (
    <section className="device-card">
      <div className="settings-line">
        <span>{text.theme}</span>
        <span className="settings-seg" role="group" aria-label={text.theme}>
          {THEMES.map((one) => (
            <button key={one} type="button" aria-pressed={theme === one} onClick={() => setTheme(one)}>
              {themeNames[one]}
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

export function SettingsPage({ selected, onSelect }: SettingsPageProps) {
  const { t, locale } = useI18n()
  const text = t.settingsScreen
  const api = useApi()
  const standing = useStanding()
  const isMember = standing.status === 'member'
  const isPhone = useMediaQuery(PHONE)
  const devices = useQuery(devicesQuery(api))
  const me = useQuery(meQuery(api))
  const confirmBefore = useConfirmBefore()
  const { theme } = useTheme()
  // One reading of Web Push in this browser for the row that shows it and the cards that speak of it.
  const webPush = useWebPush(api, useWebPushBrowser(), useThisDeviceId())
  const rows = rowsFor(isMember)
  const requested = isRowId(selected) && rows.some((row) => row.id === selected) ? selected : undefined
  // Side by side a row is always open; on a phone the list is the first screen.
  const open: RowId | undefined = requested ?? (isPhone ? undefined : rows[0]?.id)
  const isLoadingStanding = standing.status === 'loading'

  const read = (isPending: boolean, error: Error | null, value: () => string): ReactNode =>
    error !== null ? text.values.unreadable : isPending ? <Skeleton kind="short" /> : value()
  const themeName = { auto: t.settings.themeAuto, light: t.settings.themeLight, dark: t.settings.themeDark }[theme]
  const values: Record<RowId, ReactNode> = {
    browsers: read(devices.isPending, devices.error, () => text.values.count(new Set((devices.data?.orgs ?? [] /* stand-in-ok(optional): the orgs of the list read once it has come */).flatMap((org) => org.devices.map((device) => device.id))).size)),
    confirm: confirmBefore ? t.desk.inbox.settings.on : t.desk.inbox.settings.off,
    node: read(me.isPending, me.error, () => text.values.connected),
    notices: webPush.state.kind === 'loading' ? <Skeleton kind="short" /> : webPush.state.kind === 'on' ? text.values.on : text.values.off,
    look: `${themeName} · ${LOCALE_NAMES[locale]}`,
  }
  const rowTitle = (id: RowId): string => (id === 'confirm' ? t.desk.inbox.settings.title : text.rows[id])
  const aboutOf = (id: RowId): string => text.about[id]

  const detail = (id: RowId): ReactNode => {
    if (id === 'browsers') return <BrowsersSettings />
    if (id === 'confirm') return <ConfirmBeforeCard />
    if (id === 'node') return me.error === null ? <HomeNodesCard /> : <p className="empty" role="alert">{text.failed.text}</p>
    if (id === 'notices') {
      return (
        <>
          <OsNoticesCard webPush={webPush} />
          {isMember ? <DestinationsCard webPush={webPush} /> : null}
          <InstallCard />
        </>
      )
    }
    return <LookSettings />
  }

  return (
    <div className="settings" data-screen={isPhone ? (requested === undefined ? 'list' : 'detail') : undefined}>
      <section className="settings-list" aria-labelledby="settings-title">
        <h1 id="settings-title" className="page-title">
          {text.title}
        </h1>
        {isLoadingStanding ? (
          <div role="status" aria-busy="true">
            <span className="sr-only">{text.loading}</span>
            {GROUPS.map((group) => (
              <div className="settings-group" key={group}>
                <h2 className="settings-group-title">{text.groups[group]}</h2>
                <Skeleton kind="box" />
              </div>
            ))}
          </div>
        ) : (
          GROUPS.map((group) => {
            const inGroup = rows.filter((row) => row.group === group)
            return inGroup.length === 0 ? null : (
              <div className="settings-group" key={group}>
                <h2 className="settings-group-title">{text.groups[group]}</h2>
                <div className="settings-rows">
                  {inGroup.map((row) => (
                    <button key={row.id} type="button" className="settings-row" aria-current={open === row.id ? 'true' : undefined} onClick={() => onSelect(row.id, { isStep: isPhone })}>
                      <span>{rowTitle(row.id)}</span>
                      <span className="settings-value">
                        {values[row.id]}
                        <span aria-hidden="true">›</span>
                      </span>
                    </button>
                  ))}
                </div>
              </div>
            )
          })
        )}
      </section>
      {open === undefined ? null : (
        <article className="settings-detail" aria-labelledby="settings-detail-title">
          {isPhone ? (
            <button type="button" className="settings-back" onClick={() => onSelect(undefined)}>
              <span aria-hidden="true">‹ </span>
              {text.back}
            </button>
          ) : null}
          <header>
            <h2 id="settings-detail-title">{rowTitle(open)}</h2>
            <p className="muted">{aboutOf(open)}</p>
          </header>
          {detail(open)}
        </article>
      )}
    </div>
  )
}
