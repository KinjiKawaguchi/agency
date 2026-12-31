import { membersQuery } from '@/api/lazyQueries/members'
import { useOwnerAccess, type OwnerAccessByOrg } from '@/reading/useOwnerAccess'

/**
 * Whether this viewer is the owner whose org's people these are, and the node says so: the node lists the `members` capability when it serves them, and the owner's read of the
 * org's people is the test. See `useOwnerAccess` for the states.
 */
export type MembersAccess = OwnerAccessByOrg

export function useMembersAccess(): MembersAccess {
  return useOwnerAccess('members', membersQuery)
}
