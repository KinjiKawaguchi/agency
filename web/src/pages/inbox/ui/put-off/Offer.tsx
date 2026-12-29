import type { DeskItem } from '@/entities/request'
import { onDemand, OnDemandPart } from '@/shared/lib/loading'

const putOffButton = onDemand(async () => (await import('./PutOff')).PutOffButton)

/** Load the menu button only for a node that can show both groups. */
export function PutOff({ item, look }: { item: DeskItem; look: 'row' | 'head' }) {
  if (!item.canPutOff) return null
  return <OnDemandPart source={putOffButton} shape={null}>{(Button) => <Button item={item} look={look} />}</OnDemandPart>
}
