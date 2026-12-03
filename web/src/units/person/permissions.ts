/** The items of the permissions on the page of a member, in the order the page draws them. */
export type PermissionItem = 'decides' | 'signs' | 'reads' | 'orgChanges'

interface Who {
  kind: 'person' | 'agent'
  /** The page is the viewer's own (the owner's). */
  isViewer: boolean
  /** The org's root key is on the node that answers. */
  isRootNode: boolean
}

/**
 * What the page says a member may do. An agent decides nothing, signs nothing (it holds no key) and reads its own team. A person decides the requests addressed to
 * them; their role and what they read are not drawn until the node says the role (a member reads every team, an answerer only what is addressed to them), and the
 * org changes of the root key are the viewer's own, on the node that holds it.
 */
export function permissionItems({ kind, isViewer, isRootNode }: Who): PermissionItem[] {
  if (kind === 'agent') return ['decides', 'signs', 'reads']
  return isViewer && isRootNode ? ['decides', 'orgChanges'] : ['decides']
}
