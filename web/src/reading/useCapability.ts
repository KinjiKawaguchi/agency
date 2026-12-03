import { useApi } from '../api/context'
import { aboutQuery } from '../api/queries'
import { mapReading, type Reading } from './reading'
import { useRead } from './useRead'

/**
 * Whether the node lists a capability, as a reading of what the node says about itself: `loading` until it has answered, `unreadable` when it could not be read, and
 * `complete` with the answer. A screen that offers something only where the node lists it draws that from `complete` alone, so that a node that has not answered yet is
 * not read as a node that lists nothing.
 */
export function useCapability(name: string, options: { enabled?: boolean } = {}): Reading<boolean> {
  const about = useRead({ ...aboutQuery(useApi()), enabled: options.enabled !== false })
  return mapReading(about, (answer) => answer.capabilities.includes(name))
}
