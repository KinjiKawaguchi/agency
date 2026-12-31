import type { ComponentProps } from 'react'
import { NarrowMenu as Menu } from '@/shared/ui/narrow-menu'
import { NotLoaded } from '../controls/NotLoaded'

export { placeUnder } from '@/shared/ui/narrow-menu'

/** The shared menu, saying of files that did not come what the rest of the inbox says of them. */
export function NarrowMenu<Part>(props: Omit<ComponentProps<typeof Menu<Part>>, 'failed'>) {
  return <Menu {...props} failed={(failures, onTryAgain) => <NotLoaded failures={failures} onTryAgain={onTryAgain} />} />
}
