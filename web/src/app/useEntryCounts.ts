import { useApi } from '../api/context'
import { POLL_MS, devicesQuery } from '../api/queries'
import { useWaiting } from '../desk/useWaitingCount'
import { enrollmentOf } from '../device/enrollment'
import { useDeviceKey } from '../device/useDeviceKey'
import type { Reading } from '../reading/reading'
import { useCapability } from '../reading/useCapability'
import { useRead } from '../reading/useRead'
import { talkEntryCount } from '../talk/entryCount'
import { useTalkAccess } from '../talk/useTalkAccess'
import { countOfWaiting, type NavCount } from '../shared/lib/navCount'

export interface EntryCounts {
  /** The requests waiting for the viewer: the count of the inbox. */
  inbox: NavCount
  /** The browsers and apps waiting for this one to approve them: the count of the settings. */
  approvals: NavCount
  /** The new replies of every conversation, as the node counts them: the count of talk. */
  talk: NavCount
}

const NONE: NavCount = { status: 'known', count: 0 }

/** The counts the entries of the main menu carry. Only these three have one. */
export function useEntryCounts(): EntryCounts {
  const waiting = useWaiting()
  const api = useApi()
  const key = useDeviceKey()
  const devices = useRead(devicesQuery(api))
  // The list is read as often as the inbox's teams, so that a reply is counted without the talk page being open.
  const access = useTalkAccess({ pollMs: POLL_MS })
  // What the node lists is asked only once the list is there: a member the node hosts is never asked of talk, and a read of what the node says of itself would put it in the cache the access reads.
  const marks = useCapability('conversationUnread', { enabled: access.status === 'available' })
  return { inbox: countOfWaiting(waiting), approvals: approvalsOf(key, devices), talk: talkEntryCount(access, marks) }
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
