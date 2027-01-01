import type { SigningState } from '@/entities/device-key'
import type { Draft } from '@/entities/draft'
import { canDecide, type DeskItem } from '@/entities/request'
import { actionsOf } from './actions'
import { CannotSign } from './CannotSign'

interface ReasonProps {
  item: DeskItem
  draft: Draft
  signing: SigningState
}

interface CannotSignLineProps extends ReasonProps {
  /** Whether the menu to decide is open, and whether the comments are: each says the same in the place of what sends. */
  isDeciding: boolean
  isDrawn: boolean
}

/** Which of the two says the reason while it is open. Where the options come first, the menu says it under the option chosen, so not before there is one. */
function placesThatSay(item: DeskItem, draft: Draft): { menu: boolean; comments: boolean } {
  const { hasComment } = actionsOf(item, draft)
  return { menu: !hasComment || item.request.options.some((option) => option.key === draft.choice), comments: hasComment }
}

function Reason({ item, signing }: Pick<ReasonProps, 'item' | 'signing'>) {
  if (!canDecide(item) || (signing !== 'not-added' && signing !== 'unsupported')) return null
  return (
    <div className="request-cannot-sign">
      <CannotSign signing={signing} org={item.view.org} />
    </div>
  )
}

/** Under the head of the open request, that this device cannot sign and why: seen as the request is opened, and for as long as neither the menu to decide nor the comments say it. */
export function CannotSignLine({ item, draft, signing, isDeciding, isDrawn }: CannotSignLineProps) {
  const says = placesThatSay(item, draft)
  return (isDeciding && says.menu) || (isDrawn && says.comments) ? null : <Reason item={item} signing={signing} />
}

/** The same line in the menu or in the comments' place, while the files of what says it there are not here. */
export function CannotSignMeanwhile({ item, draft, signing, place }: ReasonProps & { place: 'menu' | 'comments' }) {
  return placesThatSay(item, draft)[place] ? <Reason item={item} signing={signing} /> : null
}
