import type { PageBinding, Place, PlaceBox } from '@/entities/explanation'

/** What the open request knows of its page and asks of it: the head, the box to decide and the comments read the same. */
export interface PageLinks {
  /** The places of the page, as the relay listed them; none until it has. */
  places: readonly Place[] | undefined
  /** Where the listed places are drawn in the page's frame, as the relay last said; none until it has, and none while the page does not run its scripts. */
  boxes: readonly PlaceBox[] | undefined
  /** The key the page said it recommends, as it said it: who shows it checks it against the request's options. */
  recommended: string | undefined
  /** Whether a place can be picked in the page itself: only while it runs its scripts, which is when the guard that takes the press is there. */
  canPickInPage: boolean
  isPicking: boolean
  pick: () => void
  stopPicking: () => void
  show: (place: string) => void
  binding: PageBinding
}
