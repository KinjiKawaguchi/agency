import { useCapability } from '../../../reading/useCapability'

/** Whether the node lists the capability `createTicket`: a task can be asked for only where it does (and a team of the unit gave a place for one). Apart from `useCreateTicket`, which signs and keeps the decision, so that what only asks whether to offer it does not load that. */
export function useCanCreateTicket(): boolean {
  const capability = useCapability('createTicket')
  return capability.status === 'complete' && capability.value
}
