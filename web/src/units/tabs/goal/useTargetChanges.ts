import { useEffect, useRef, useState } from 'react'
import { useQueryClient } from '@tanstack/react-query'
import type { Kpi } from '../../../../../bindings/Kpi'
import { useApi } from '../../../api/context'
import { aboutQuery, meQuery, orgDefinitionQuery } from '../../../api/queries'
import { useRead } from '../../../reading/useRead'
import type { TabProps } from '..'
import { heldTargetOfRequest, type HeldTarget } from './heldTargets'
import { choicesOf, findKpi, heldFrom, heldNow, IDENTITY_READ, isOwnerOfRoot, shouldReadChart } from './targetAccess'
import type { TargetChangeAnswer, TargetRequest } from './targetChanges'

export interface TargetChanges {
  /** Whether the viewer is offered a change of this unit's targets: the owner of the root's node, toward a node that lists `targetChanges`. Nothing is offered until the node has said. */
  isOffered: boolean
  /** The changes of this unit's targets that wait for the signature, and the one the node has just been asked for until `/api/me` has been read again. */
  held: readonly HeldTarget[]
  /** The KPIs of the definition that a target can be set for: not those the unit has a target for (they have Edit) or has a change held for. Empty until the definition is read. */
  choices: readonly Kpi[]
  /** A KPI by its id, as the chart or the definition lists it. */
  findKpi: (id: string) => Kpi | undefined
  /** What the node answered a request: the line of a held change starts, and what is signed is read again. */
  completed: (answer: TargetChangeAnswer, request: TargetRequest) => void
}

/**
 * What the 目標 tab needs to offer the owner a change of a unit's targets. The three reads (the node's capabilities, the identity, the definition) are readings: nothing is
 * offered while one has not answered, and an identity the node refuses ends the offer.
 */
export function useTargetChanges({ org, unit, chart }: TabProps): TargetChanges {
  const api = useApi()
  const client = useQueryClient()
  const about = useRead(aboutQuery(api))
  const isSupported = about.status === 'complete' && about.value.capabilities.includes('targetChanges')
  // Stryker disable next-line all: the app shell reads the identity whatever the node lists, so this read's own `enabled` decides nothing a screen can see; it is here so that this hook never asks for the identity of a node that does not take target changes
  const me = useRead({ ...meQuery(api), ...IDENTITY_READ, enabled: isSupported })
  const definition = useRead({ ...orgDefinitionQuery(api, org), enabled: isSupported })
  const [receipt, setReceipt] = useState<HeldTarget>()
  const unitRow = chart.units.find((one) => one.id === unit)
  const isOffered = isSupported && unitRow !== undefined && me.status === 'complete' && isOwnerOfRoot(me.value, org)
  const held = heldNow(heldFrom(me, org, unit), receipt)
  const isWaiting = held.length > 0
  const wasWaiting = useRef(isWaiting)
  useEffect(() => {
    // A change that is no longer held was signed, rejected or lapsed: the chart is read once, and the line goes whatever it shows.
    if (shouldReadChart(wasWaiting.current, isWaiting)) void client.invalidateQueries({ queryKey: ['org-chart', org] })
    wasWaiting.current = isWaiting
  }, [isWaiting, client, org])
  const kpis = definition.status === 'complete' ? definition.value.kpis : undefined
  // Stryker disable next-line OptionalChaining: the unit is offered only when the chart lists it, so its row is there
  const choices = isOffered && kpis !== undefined ? choicesOf(kpis, unitRow?.targets, held) : []
  const completed = (answer: TargetChangeAnswer, request: TargetRequest): void => {
    if (answer.kind === 'held') setReceipt(heldTargetOfRequest(request))
    void client.invalidateQueries({ queryKey: ['me'] }).then(() => {
      // Stryker disable next-line OptionalChaining: the identity's query exists once it has been invalidated
      if (client.getQueryState(['me'])?.status === 'success') setReceipt(undefined)
    })
    if (answer.kind === 'changed') void client.invalidateQueries({ queryKey: ['org-chart', org] })
  }
  return { isOffered, held, choices, findKpi: (id) => findKpi(id, chart.kpis, kpis), completed }
}
