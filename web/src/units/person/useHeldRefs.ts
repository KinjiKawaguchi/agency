import { useApi } from '../../api/context'
import { ticketsQuery } from '../../api/lazyQueries/tickets'
import { useRead } from '../../reading/useRead'
import { useTasksAccess } from '../tabs/tasks/useTasksAccess'
import { heldRefs } from './heldRefs'

const NOT_READ: ReadonlySet<string> = new Set()

/**
 * The refs of the tasks a member holds, for the moves of their tasks in their recent activity. The tickets are the owner's alone, so a viewer they are not given to has
 * none, and a read that fails adds nothing here: the tasks they hold say it on their own. `isReading` is true while the access or the tickets are still being read, so that the
 * list is not drawn as complete before the moves can be in it. The read is the one the held tasks make, kept by the query.
 */
export function useHeldRefs(org: string, names: ReadonlyMap<string, string>): { refs: ReadonlySet<string>; isReading: boolean } {
  const api = useApi()
  const access = useTasksAccess({ org })
  const isEnabled = access === 'available' && names.size > 0
  const tickets = useRead({ ...ticketsQuery(api, org), enabled: isEnabled })
  const refs = tickets.status === 'complete' && isEnabled ? heldRefs(tickets.value, names) : NOT_READ
  return { refs, isReading: access === 'loading' || (isEnabled && tickets.status === 'loading') }
}
