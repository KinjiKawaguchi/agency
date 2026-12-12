import type { About, Me } from '../../api/clientApi'

/** The region is the node's owner's (the route is theirs alone), on a node that lists the `convergence` capability: anyone else, or an older node, is never asked. */
export const showsConvergence = (me: Me, about: About): boolean => me.guest === undefined && about.capabilities.includes('convergence')
