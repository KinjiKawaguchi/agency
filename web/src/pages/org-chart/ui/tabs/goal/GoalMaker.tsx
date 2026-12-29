import { useState } from 'react'
import type { Kpi } from '../../../../../../../bindings/Kpi'
import type { Numbers } from './GoalCard'
import { NewTarget } from './NewTarget'
import { NumberPick } from './NumberPick'
import type { TargetSend } from './useTargetRequest'
import './goalMaker.css'

interface Props {
  org: string
  /** The numbers a target can be set for. */
  kpis: readonly Kpi[]
  numbers: Numbers
  request: TargetSend
}

/** A new target in two steps: one of the numbers, then what it should reach and by when. */
export function GoalMaker({ org, kpis, numbers, request }: Props) {
  const [pickedId, setPickedId] = useState<string>()
  // A number that stops being a choice (a change of it waits for the signature) takes the second step with it.
  const picked = kpis.find((one) => one.id === pickedId)
  if (picked === undefined) return <NumberPick org={org} kpis={kpis} numbers={numbers} onPick={(kpi) => setPickedId(kpi.id)} />
  return <NewTarget key={picked.id} kpi={picked} numbers={numbers} request={request} onBack={() => { request.reset(); setPickedId(undefined) }} />
}
