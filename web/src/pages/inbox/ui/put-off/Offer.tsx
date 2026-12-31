import type { PutOffProps } from './PutOff'
import { onDemand, OnDemandPart } from '@/shared/lib/loading'

const putOffButton = onDemand(async () => (await import('./PutOff')).PutOffButton)

/** Load the menu button only for a node that can show both groups. */
export function PutOff(props: PutOffProps) {
  if (!props.item.canPutOff) return null
  return <OnDemandPart source={putOffButton} shape={null}>{(Button) => <Button {...props} />}</OnDemandPart>
}
