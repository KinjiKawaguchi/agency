import { holderNamed, WhoCard } from '@/entities/participant'
import { useI18n } from '@/i18n'
import '@/i18n/areas/unitTasks'

/** Who holds an open task or project, by the team's name for them, with their card; that nobody does where nobody does. */
export function HolderName({ org, team, teamName, holder }: { org: string; team: string; teamName: string; holder: string | undefined }) {
  const { t } = useI18n()
  if (holder === undefined) return <span className="ut-tag">{t.unitTasks.row.unassigned}</span>
  return (
    <WhoCard isPressed side="bottom" who={holderNamed(org, team, holder, teamName)}>
      <span className="ut-tag">{holder}</span>
    </WhoCard>
  )
}
