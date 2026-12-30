import { Link, useRouterState } from '@tanstack/react-router'
import { lazy, Suspense, useEffect, useState, type ReactElement, type ReactNode } from 'react'
import { askAgain } from '../shared/lib/loading'
import { SidebarMenuSubRoom } from '../shared/ui/sidebar'
import type { NavCount } from '../shared/lib/navCount'
import { keepLines, linesOf } from './entryRoom'
import { isWaiting, lastAtOf, openItems } from '../entities/request'
import { compareNewestFirst } from '../i18n/instant'
import { useCapability } from '../reading/useCapability'
import { useTalkAccess } from '@/entities/conversation'
import { hasUndelivered } from '@/entities/message-delivery'
import { useTeams } from '../teams/useTeams'
import type { ShownAgent } from '@/api/conversationAnswers'

/** One thing that waits under an entry of the main menu, and the link that opens it. */
export interface EntryRow {
  key: string
  name: string
  /** The team of an agent, where another row has an agent of the same name. */
  team?: string
  /** What the pointer reads: the name in full, with the team where two rows may have the same one. */
  title: string
  link: ReactElement<Record<string, unknown>>
  isOpen: boolean
  /** The agent of a conversation, for their card. */
  agent?: ShownAgent
  /** The new replies of a conversation, as the node counts them. */
  unread?: number
}

const EntryRows = lazy(() => askAgain(() => import('./EntryRows')).catch(() => ({ default: () => null })))

interface RowsProps {
  entry: 'desk' | 'talk'
  label: string
  status: NavCount['status'] | undefined
  initialLines: number
  onNamed: (named: boolean) => void
}

/**
 * What waits for the viewer under the inbox and under talk: the requests that are theirs to decide, the newest post first as the inbox lists them, and the conversations with replies they
 * have not read. A conversation that is open keeps its row, though opening it reads its replies: a row that is pressed does not go from under the pointer.
 * They are read from the same answers as the entries' counts, so nothing more is asked. While those are read the rows are not known (undefined), and the entry's badge says that it is being read; when a
 * part of them cannot be read, the rest is shown and the badge carries the warning.
 */
export default function DesktopRows(props: RowsProps): ReactNode {
  const location = useRouterState({ select: (state) => state.location })
  return props.entry === 'desk' ? <InboxRows {...props} location={location} /> : <TalkRows {...props} location={location} />
}

function InboxRows({ location, ...props }: RowsProps & { location: Place }) {
  return <Waiting {...props} rows={useInboxRows(location)} />
}

function TalkRows({ location, ...props }: RowsProps & { location: Place }) {
  return <Waiting {...props} rows={useTalkRows(location)} />
}

/** A conversation that is open has its row with no new reply too; the next visit does not find it there. */
const lastingRows = (entry: string, rows: readonly EntryRow[]): readonly EntryRow[] =>
  entry === 'talk' ? rows.filter((row) => row.unread !== undefined || (row.agent !== undefined && hasUndelivered(row.agent))) : rows

/**
 * What waits under an entry. While it is read, the room it took the last time is held, so that the entries below stay where they are when it comes. Where a part of it cannot be read, that room
 * stays for this visit under the rows that are there. The next visit holds what the rows took, so that no room is left for good for a team that never answers.
 */
function Waiting({ entry, label, rows, status, initialLines, onNamed }: RowsProps & { rows: readonly EntryRow[] | undefined }) {
  const [held, setHeld] = useState(initialLines)
  const isNamed = rows?.some((row) => row.isOpen) === true
  useEffect(() => {
    onNamed(isNamed)
    return () => onNamed(false)
  }, [isNamed, onNamed])
  const lines = rows === undefined ? held : linesOf(rows)
  const kept = rows === undefined || (status !== 'known' && status !== 'unreadable') ? undefined : linesOf(lastingRows(entry, rows))
  // Once every part was read, no more room is held than the rows take: what comes later grows into its place, and a later read that fails opens no gap.
  if (rows !== undefined && status !== 'unreadable' && held > lines) setHeld(lines)
  useEffect(() => {
    if (kept !== undefined) keepLines(entry, kept)
  }, [entry, kept])
  const room = held > 0 ? <SidebarMenuSubRoom lines={lines} /> : null
  if (rows === undefined) return room
  return (
    <>
      {rows.length === 0 ? null : (
        <Suspense fallback={room}>
          <EntryRows label={label} rows={rows} isRoomHeld={held > 0} />
        </Suspense>
      )}
      {status === 'unreadable' && held > lines ? <SidebarMenuSubRoom lines={held - lines} /> : null}
    </>
  )
}

interface Place {
  pathname: string
  search: { item?: unknown }
}

function useInboxRows({ pathname, search }: Place): readonly EntryRow[] | undefined {
  const { teams, isLoading } = useTeams()
  if (isLoading) return undefined
  return openItems(teams)
    .filter(isWaiting)
    .toSorted((a, b) => compareNewestFirst(lastAtOf(a.request), lastAtOf(b.request)))
    .map(({ key, request }) => ({
      key,
      name: request.title,
      title: request.title,
      link: <Link to="/desk" search={{ item: key }} />,
      isOpen: pathname === '/desk' && search.item === key,
    }))
}

function useTalkRows({ pathname }: Place): readonly EntryRow[] | undefined {
  const access = useTalkAccess()
  // Delivery is independent of read marks: a node that keeps none can still report a message that did not arrive.
  const marks = useCapability('conversationUnread', { enabled: access.status === 'available' })
  if (access.status === 'loading' || (access.status === 'available' && marks.status === 'loading')) return undefined
  if (access.status !== 'available') return []
  const canCount = marks.status === 'complete' && marks.value
  const rows = access.list.agents.flatMap((agent) => {
    const { org, team, teamLabel, talkWith, label, unread } = agent
    const isOpen = pathname === `/talk/${[org, team, talkWith].map(encodeURIComponent).join('/')}`
    const hasUnread = canCount && unread !== undefined && unread > 0
    if (!hasUndelivered(agent) && !hasUnread && !(canCount && isOpen)) return []
    const link = <Link to="/talk/$org/$team/$talkWith" params={{ org, team, talkWith }} />
    return [{ teamLabel, row: { key: `${org}/${team}/${talkWith}`, name: label, title: `${label} · ${teamLabel}`, link, isOpen, agent, ...(hasUnread ? { unread } : {}) } }]
  })
  // Two teams may each have an agent of one name: those rows say the team too.
  return rows.map(({ teamLabel, row }) => (rows.some((other) => other.row !== row && other.row.name === row.name) ? { ...row, team: teamLabel } : row))
}
