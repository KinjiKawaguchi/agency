// reading-exception(2027-01-31, #1733): read with the query's own result, not yet through the reading type
import { useQuery } from '@tanstack/react-query'
import { useApi } from '../../api/context'
import { ticketsQuery } from '../../api/queries'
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
  const tickets = useQuery({ ...ticketsQuery(api, org), enabled: isEnabled })
  const refs = tickets.data === undefined || !isEnabled ? NOT_READ : heldRefs(tickets.data, names)
  return { refs, isReading: access === 'loading' || (isEnabled && tickets.isPending) }
}
