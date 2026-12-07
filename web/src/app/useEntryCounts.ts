import { useApi } from '../api/context'
import { devicesQuery } from '../api/queries'
import { useWaiting } from '../desk/useWaitingCount'
import { enrollmentOf } from '../device/enrollment'
import { useDeviceKey } from '../device/useDeviceKey'
import type { Reading } from '../reading/reading'
import { useRead } from '../reading/useRead'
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
  const devices = useRead(devicesQuery(api))
  return { inbox: countOfWaiting(waiting), approvals: approvalsOf(key, devices) }
}

// The devices this one can approve: other devices' requests, and only once this device is added in some org; before that there is nothing to count.
function approvalsOf(key: ReturnType<typeof useDeviceKey>, devices: Reading<Parameters<typeof enrollmentOf>[1]>): NavCount {
  if (key.status !== 'ready') return NONE
  // A read that has failed stays unreadable while it is tried again (`useReading`): it is not "loading" again each time the poll starts.
  if (devices.status === 'unreadable') return { status: 'unreadable' }
  if (devices.status !== 'complete') return { status: 'loading' }
  if (enrollmentOf(key.key.publicKey, devices.value).status !== 'enrolled') return NONE
  return { status: 'known', count: devices.value.requests.filter((request) => request.publicKey !== key.key.publicKey).length }
}
