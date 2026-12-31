import { useApi } from '@/api/context'
import { conversationsQuery, devicesQuery } from '@/api/queries'
import { custodyIn } from '@/device/enrollment'
import { useDeviceKey } from '@/device/useDeviceKey'
import { useReadDetail, type ReadDetail } from '@/shared/reading'

/** The answer of a read whose last turn worked; nothing while it is read, and nothing after a failure, also where an older answer is held. */
const answerOf = <T,>({ reading, failure }: ReadDetail<T>): T | undefined => (failure === undefined && reading.status === 'complete' ? reading.value : undefined)

/**
 * Whether it is known that the team takes no words from this browser. A team takes the words of an answer or a comment under the setting it takes messages under, so the list of the agents to talk
 * to says it: each names where a device must keep its key for its team to take what it writes. `false` is "not known", never "taken": the list or the devices are not read, the last read failed, the
 * node lists no agent of the team, or the org does not hold this browser's key.
 *
 * Nothing is asked of the node for it: both answers are taken as other parts of the page have read them.
 */
export function useAreWordsRefused(org: string, team: string): boolean {
  const api = useApi()
  const key = useDeviceKey()
  const devices = answerOf(useReadDetail({ ...devicesQuery(api), enabled: false }))
  const list = answerOf(useReadDetail({ ...conversationsQuery(api), enabled: false }))
  if (key.status !== 'ready' || devices === undefined) return false
  const own = custodyIn(devices, key.key.publicKey, org)
  const takes = list?.agents.find((agent) => agent.org === org && agent.team === team)?.takesCustody
  return own !== undefined && takes !== undefined && !takes.includes(own)
}
