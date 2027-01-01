import { Link, useRouterState } from '@tanstack/react-router'
import { useApi } from '../api/context'
import { devicesPoll, devicesQuery } from '../api/queries'
import { useRead } from '@/shared/reading'
import { useI18n } from '../i18n'
import { useSaidByPage } from '../shared/saidByPage'
import { plainLook } from '../shared/ui/plain-button'
import { enrollmentOf, useDeviceKey } from '@/entities/device-key'
import { noticePollMs } from './noticePoll'
import './deviceNotice.css'

/**
 * On any screen but the devices one: tells a person whose device is not added yet to add it, in one
 * sentence that says why, or that it waits for a confirmation. Silent once the device is added, when
 * the browser cannot make keys, or while the node has not answered.
 */
export function AddDeviceNotice() {
  const { t } = useI18n()
  const api = useApi()
  const key = useDeviceKey()
  const { registration } = useSaidByPage()
  // While this device is not added, the list is read often, so the notice changes when it asks and goes when it is approved.
  const devices = useRead({ ...devicesQuery(api), refetchInterval: (query) => devicesPoll(query, noticePollMs(key, query.state.data)) })
  const path = useRouterState({ select: (state) => state.location.pathname })
  // Stryker disable next-line ConditionalExpression,StringLiteral: `/devices` only redirects to `/settings` (checked next), so this is the one render before the redirect, which no test can stop at.
  if (key.status !== 'ready' || devices.status !== 'complete' || path === '/devices' || path === '/settings') return null
  const { status } = enrollmentOf(key.key.publicKey, devices.value)
  if (status === 'enrolled' || (status !== 'pending' && registration > 0)) return null
  return (
    <div className="device-notice" role="status">
      <p>{status === 'pending' ? t.devices.promptPending : t.devices.promptNone}</p>
      <Link className={plainLook('primary')} to="/devices">
        {status === 'pending' ? t.devices.promptSee : t.devices.promptAdd}
      </Link>
    </div>
  )
}
