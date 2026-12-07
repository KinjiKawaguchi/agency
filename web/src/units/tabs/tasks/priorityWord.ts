import type { ShownPriority } from '../../../api/ticketsAnswers'

/** The word of a priority the tab uses: a word this page does not know is said as none, as its icon draws it. Apart from the icons, so that what only names a priority does not load them. */
export const priorityWord = (priority: ShownPriority | undefined): 'highest' | 'high' | 'medium' | 'low' | 'deferred' | 'none' => (priority === undefined || priority === 'unknown' ? 'none' : priority)
