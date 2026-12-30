import { useQueryClient } from '@tanstack/react-query'
import { useMemo, useState, type ReactNode } from 'react'
import { useApi } from '@/api/context'
import { aboutQuery } from '@/api/queries'
import { useI18n } from '@/i18n'
import { IconButton } from '@/icons/IconButton'
import { readAgain } from '@/reading/readAgain'
import { useRead } from '@/reading/useRead'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { ProjectList } from '../ProjectList'
import { projectRows } from '../taskModel'
import { shortTitle, type Project } from '@/entities/task'
import { ProgressBars } from './ProgressBars'
import { progressRows } from './progressModel'
import { projectsProgressQuery } from './projectsProgressQuery'
import './progress.css'
import '@/i18n/areas/projectProgress'

interface Props {
	org: string
	projects: readonly Project[]
	/** The teams of the unit: the progress of the org's other teams is not this tab's. */
	teams: readonly string[]
	teamName: ((teams: readonly string[]) => string) | undefined
	selected: string | undefined
	detail?: boolean
	fallback?: import('react').ReactElement
	onSelect: (key: string) => void
	childrenOf?: ((key: string) => ReactNode) | undefined
}

/**
 * The project headings show completion from the tickets. When the node also serves progress history, the ring opens its time-window bars.
 * The project detail shows its own time windows directly.
 */
export function ProjectsWithProgress(props: Props) {
	const api = useApi()
	const about = useRead(aboutQuery(api))
	// The project list is available as soon as the tickets are read.
	if (about.status !== 'complete' || !about.value.capabilities.includes('projectProgress')) return props.detail ? (props.fallback ?? <></>) : <ProjectList {...props} />
	return <ProgressRead {...props} />
}

function ProgressRead({ org, projects, teams, teamName, selected, onSelect, detail, fallback, childrenOf }: Props) {
	const api = useApi()
  const { t } = useI18n()
  const [historyFor, setHistoryFor] = useState<string>()
	const queryClient = useQueryClient()
	const query = projectsProgressQuery(api, org)
	const read = useRead(query)
	const shown = useMemo(
		() => (read.status === 'complete' && read.value.status === 'available' ? { answer: read.value.data, rows: progressRows(projects, read.value.data) } : undefined),
		[read, projects],
	)
	if (read.status === 'loading') return detail ? (fallback ?? <></>) : <ProgressSkeleton projects={projects} />
	if (read.status === 'unreadable') return <ProgressFailed onRetry={() => void readAgain(queryClient, query.queryKey)} />
	if (shown === undefined) return detail ? (fallback ?? <></>) : <ProjectList projects={projects} teamName={teamName} selected={selected} onSelect={onSelect} childrenOf={childrenOf} />
	const { answer, rows } = shown
	// Stryker disable next-line ArrayDeclaration: a team not of the unit is dropped, so another default list of such teams says the same
	const cut = (answer.cut ?? []).filter((team) => teams.includes(team)) // stand-in-ok(optional): the node leaves `cut` out when no team was cut
  if (detail) return <ProgressBars rows={rows} answer={answer} cut={cut} selected={selected} onSelect={onSelect} detail />
  const first = rows.find((row) => row.key === historyFor)
  const ordered = first === undefined ? rows : [first, ...rows.filter((row) => row !== first)]
  const history = {
    open: historyFor,
    label: t.projectProgress.historyOf,
    toggle: (key: string) => setHistoryFor((open) => open === key ? undefined : key),
    content: <ProgressBars rows={ordered} answer={answer} cut={cut} selected={historyFor} onSelect={onSelect} />,
  }
  return <ProjectList projects={projects} teamName={teamName} selected={selected} onSelect={onSelect} childrenOf={childrenOf} history={history} />
}

/** The rows while the node is asked: the names, which the tickets already gave, and bars where the counts will be. */
function ProgressSkeleton({ projects }: { projects: readonly Project[] }) {
	const { t } = useI18n()
	return (
		<Loading>
			<ul className="pp-rows" aria-label={t.projectProgress.label}>
				{projectRows(projects).map((project) => (
					<li key={project.key} className="pp-row">
						<span className="pp-name">
							<span className="pp-ring-space" />
							<strong>{shortTitle(project.epic.title)}</strong>
							<span className="muted">{project.epic.ref}</span>
						</span>
						<Skeleton />
					</li>
				))}
			</ul>
		</Loading>
	)
}

function ProgressFailed({ onRetry }: { onRetry: () => void }) {
	const { t } = useI18n()
	return (
		<div className="pp-failed" role="alert">
			<p>{t.projectProgress.failed}</p>
			<IconButton icon="refresh" label={t.projectProgress.reload} className="pp-reload" onClick={onRetry} />
		</div>
	)
}
