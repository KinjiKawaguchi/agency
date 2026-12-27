import type { PageCommand, PagePhase } from '../ui/page/usePageSession'
import type { PageNews } from './places'

/** What the page's frame is given to tell the header and to take its commands. */
export interface PageBinding {
  onNews: (news: PageNews) => void
  onPhase: (phase: PagePhase) => void
  control: { current: ((command: PageCommand) => void) | null }
}
