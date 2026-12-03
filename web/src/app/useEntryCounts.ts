// reading-exception(2027-01-31, #1733): read with the query's own result, not yet through the reading type
import { useQuery } from '@tanstack/react-query'
import { useApi } from '../api/context'
import { devicesQuery } from '../api/queries'
import { useWaiting } from '../desk/useWaitingCount'
import { enrollmentOf } from '../device/enrollment'
import { useDeviceKey } from '../device/useDeviceKey'
import { countOfWaiting, type NavCount } from './navCount'

export interface EntryCounts {
  /** The requests waiting for the viewer: the count of the inbox. */
  inbox: NavCount
  /** The browsers and apps waiting for this one to approve them: the count of the settings. */
  approvals: NavCount
}

const NONE: NavCount = { status: 'known', count: 0 }

/** The counts the entries of the main menu carry. Only these two have one. */
export function useEntryCounts(): EntryCounts {
  const waiting = useWaiting()
  const api = useApi()
  const key = useDeviceKey()
  const devices = useQuery(devicesQuery(api))
  return { inbox: countOfWaiting(waiting), approvals: approvalsOf(key, devices) }
}

// The devices this one can approve: other devices' requests, and only once this device is added in some org; before that there is nothing to count.
function approvalsOf(key: ReturnType<typeof useDeviceKey>, devices: { data: Parameters<typeof enrollmentOf>[1] | undefined; isPending: boolean; isError: boolean; errorUpdateCount: number }): NavCount {
  if (key.status !== 'ready') return NONE
  // A read that has failed stays unreadable while it is tried again: it is not "loading" again each time the poll starts.
  if (devices.data === undefined && (devices.isError || devices.errorUpdateCount > 0)) return { status: 'unreadable' }
  if (devices.data === undefined) return { status: 'loading' }
  if (enrollmentOf(key.key.publicKey, devices.data).status !== 'enrolled') return NONE
  return { status: 'known', count: devices.data.requests.filter((request) => request.publicKey !== key.key.publicKey).length }
}
