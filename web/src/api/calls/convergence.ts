import type { OrgConvergence } from '../../../../bindings/OrgConvergence'
import { at } from '../routes'
import { checked, type Transport } from './transport'

export type { ConvergenceNode } from '../../../../bindings/ConvergenceNode'
export type { NewestVersion } from '../../../../bindings/NewestVersion'
export type { NodeConvergenceEntry } from '../../../../bindings/NodeConvergenceEntry'
export type { NodeConvergenceState } from '../../../../bindings/NodeConvergenceState'
export type { OrgConvergence } from '../../../../bindings/OrgConvergence'
export type { TeamConvergence } from '../../../../bindings/TeamConvergence'

export interface ConvergenceCalls {
  /** Which version of the org's definition each node of the org holds against the newest, and how far each of its teams is, the home node first. The owner's alone (403 for anyone else, 404 for an org the node does not hold). */
  orgConvergence: (org: string) => Promise<OrgConvergence>
}

// The readers of a region that loads on demand are fetched with it, not with the script every page loads: nothing reads an answer before the region is asked for.
export const convergenceCalls = ({ get }: Transport): ConvergenceCalls => ({
  orgConvergence: async (org) => {
    const raw = await get<unknown>(at('GET /api/orgs/{org}/convergence', { org }))
    return checked((await import('../convergenceAnswers')).readConvergence)(raw)
  },
})
