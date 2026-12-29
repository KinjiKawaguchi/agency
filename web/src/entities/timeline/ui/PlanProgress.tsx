// How many steps of a plan are done, to stand beside the timeline's name.
import { useI18n } from '@/i18n'
import '@/i18n/areas/timeline'
import { ProgressRing } from '@/shared/ui/progress-ring'
import type { Progress } from '../model/shownPlan'

export function PlanProgress({ progress }: { progress: Progress }) {
  const { t } = useI18n()
  return progress.total === 0 ? null : <ProgressRing done={progress.done} total={progress.total} label={t.timeline.progress(progress.done, progress.total)} />
}
