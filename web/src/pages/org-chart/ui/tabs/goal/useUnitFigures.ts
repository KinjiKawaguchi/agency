import type { TargetFigure, UnitReadings } from '@/api/outcomesApi'
import { useApi } from '@/api/context'
import { unitReadingsQuery } from '@/api/lazyQueries/outcomes'
import { completeOf, useCapability } from '@/shared/reading'
import { useOwnersRead } from './useOwnersRead'

/**
 * Where the targets stand by each unit's own numbers, for the owner of a node that says so. `none` for anyone else and for a node that does not give them: the tab
 * then draws what it draws without them. `keptFrom` is when they were read, where they could not be read since.
 */
export type UnitStanding =
  | { state: 'none' | 'loading' | 'failed' }
  | { state: 'ready'; of: (unit: string, kpi: string) => TargetFigure | undefined; keptFrom: number | undefined }

const NONE: UnitStanding = { state: 'none' }

function standingOf(answer: UnitReadings, keptFrom: number | undefined): UnitStanding {
  const units = new Map(answer.units.map((one) => [one.unit, new Map(one.targets.map((target) => [target.kpi, target]))]))
  return { state: 'ready', of: (unit, kpi) => units.get(unit)?.get(kpi), keptFrom }
}

/** `isOwner` is that the node has answered this viewer with the org's numbers: nothing is asked of it before. */
export function useUnitFigures({ org, unit, version }: { org: string; unit: string; version: number }, isOwner: boolean): UnitStanding {
  const api = useApi()
  const capability = useCapability('unitReadings', { enabled: isOwner })
  const isListed = isOwner ? completeOf(capability) : undefined
  const { reading, isRefused, keptFrom } = useOwnersRead({ ...unitReadingsQuery(api, org, unit, version), enabled: isListed === true })
  // A node that cannot say what it serves is taken not to give them: the tab keeps to what it draws without them.
  const isOffered = isOwner && capability.status === 'unreadable' ? false : isListed
  if (!isOwner || isOffered === false || isRefused) return NONE
  if (reading.status === 'complete') return standingOf(reading.value, keptFrom)
  return { state: reading.status === 'unreadable' ? 'failed' : 'loading' }
}
