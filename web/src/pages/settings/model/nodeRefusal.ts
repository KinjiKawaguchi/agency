import { MAX_NODES, type HomeNodes, type ListedNode } from '@/entities/node/home-node'

/** Why a node would not come into the list: it is the one this page is from, the node's configuration lists it already, or the list is full. */
export type NodeRefusal = 'own' | 'from-node' | 'full'

/** The refusal for this address, if there is one. A node the owner added before is no such case: the new name takes its place. */
export function nodeRefusalOf({ others }: HomeNodes, listed: readonly ListedNode[], origin: string, selfOrigin: string): NodeRefusal | undefined {
  if (origin === selfOrigin) return 'own'
  if (listed.some((one) => one.isFromNode && one.origin === origin)) return 'from-node'
  return others.length >= MAX_NODES && !others.some((one) => one.origin === origin) ? 'full' : undefined
}
