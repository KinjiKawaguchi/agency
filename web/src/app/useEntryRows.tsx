import '../i18n/areas/rootChanges'
import { Link, useRouterState } from '@tanstack/react-router'
import { lazy, Suspense, useEffect, useState, type ReactElement, type ReactNode } from 'react'
import { askAgain } from '../shared/lib/loading'
import { SidebarMenuSubRoom } from '../shared/ui/sidebar'
import type { NavCount } from '../shared/lib/navCount'
import { keepLines, linesOf } from './entryRoom'
import { failedAnswerAnchor, lastAtOf, openItems, stoppedRequestsOf, waitingForViewer, type DeskItem, type FailedAnswer } from '../entities/request'
import { compareNewestFirst } from '../i18n/instant'
import { useI18n } from '../i18n'
import { rootChangesOf, type HeldChange } from '../entities/root-change'
import { titleOfChange } from '../entities/root-change-wording'
import { useOutbox } from '@/entities/outbox'
import { printable } from '../shared/printable'
import { useCapability } from '@/shared/reading'
import { useTalkAccess } from '@/entities/conversation'
import { hasUndelivered } from '@/entities/message-delivery'
import { useTeams } from '@/entities/team'
import type { ShownAgent } from '@/api/conversationAnswers'

/** One thing that waits under an entry of the main menu, and the link that opens it. */
export interface EntryRow {
  key: string
  name: string
  /** The team of an agent whose name is shared by another agent in the list. */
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
 * What waits for the viewer under the inbox and under talk: the replies and signatures in the inbox's order, and the conversations with replies they
 * have not read. A conversation that is open keeps its row, though opening it reads its replies: a row that is pressed does not go from under the pointer.
 * They are read from the same answers as the entries' counts, so nothing more is asked. Until one of them has a row the rows are not known (undefined). While a part of them is still being read, or
 * cannot be read, the rest is shown, and the entry's badge says which of the two it is.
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
 * What waits under an entry. While it is read, the room it took the last time is held, so that the entries below stay where they are when it comes. Where a part of it is still being read or cannot
 * be read, that room stays under the rows that are there, for this visit at the longest. The next visit holds what the rows took, so that no room is left for good for a team that never answers.
 */
function Waiting({ entry, label, rows, status, initialLines, onNamed }: RowsProps & { rows: readonly EntryRow[] | undefined }) {
  const [held, setHeld] = useState(initialLines)
  const isNamed = rows?.some((row) => row.isOpen) === true
  useEffect(() => {
    onNamed(isNamed)
    return () => onNamed(false)
  }, [isNamed, onNamed])
  const lines = rows === undefined ? held : linesOf(rows)
  const isPartMissing = status === 'loading' || status === 'unreadable'
  const kept = rows === undefined || (status !== 'known' && status !== 'unreadable') ? undefined : linesOf(lastingRows(entry, rows))
  // Once every part was read, no more room is held than the rows take: what comes later grows into its place, and a later read that fails opens no gap.
  if (rows !== undefined && !isPartMissing && held > lines) setHeld(lines)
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
      {isPartMissing && held > lines ? <SidebarMenuSubRoom lines={held - lines} isUnderRows={rows.length > 0} /> : null}
    </>
  )
}

interface Place {
  pathname: string
  search: { item?: unknown }
}

function useInboxRows({ pathname, search }: Place): readonly EntryRow[] | undefined {
  const read = useTeams()
  const { me, teams, isLoading } = read
  const { entries } = useOutbox()
  const { t } = useI18n()
  if (me === undefined) return isLoading ? undefined : []
  const at = (row: DeskItem | HeldChange | FailedAnswer): string => ('phase' in row ? row.createdAt : 'request' in row ? lastAtOf(row.request) : row.receivedAt)
  const stopped = stoppedRequestsOf(read, openItems(teams), entries)
  // A team that does not answer is asked for half a minute: what the others have is shown meanwhile, as in the inbox.
  if (isLoading && stopped.rows.length === 0) return undefined
  return waitingForViewer(stopped.rows, rootChangesOf(me), stopped.disclosures, (item) => item, stopped.backed)
    .toSorted((a, b) => Number('phase' in a) - Number('phase' in b) || compareNewestFirst(at(a), at(b)))
    .map((row) => {
      if ('phase' in row) {
        const key = failedAnswerAnchor(row)
        const title = printable(row.itemTitle)
        return { key, name: title, title, link: <Link to="/desk" hash={key} />, isOpen: false }
      }
      const key = 'request' in row ? row.key : `sign:${row.id}`
      const title = 'request' in row ? row.request.title : titleOfChange(row, t.rootChanges)
      return { key, name: title, title, link: <Link to="/desk" search={{ item: key }} />, isOpen: pathname === '/desk' && search.item === key }
    })
}

function useTalkRows({ pathname }: Place): readonly EntryRow[] | undefined {
  const access = useTalkAccess()
  // Delivery is independent of read marks: a node that keeps none can still report a message that did not arrive.
  const marks = useCapability('conversationUnread', { enabled: access.status === 'available' })
  if (access.status === 'loading' || (access.status === 'available' && marks.status === 'loading')) return undefined
  if (access.status !== 'available') return []
  const canCount = marks.status === 'complete' && marks.value
  const { agents } = access.list
  return agents.flatMap((agent) => {
    const { org, team, teamLabel, talkWith, label, unread } = agent
    const isOpen = pathname === `/talk/${[org, team, talkWith].map(encodeURIComponent).join('/')}`
    const hasUnread = canCount && unread !== undefined && unread > 0
    if (!hasUndelivered(agent) && !hasUnread && !(canCount && isOpen)) return []
    const link = <Link to="/talk/$org/$team/$talkWith" params={{ org, team, talkWith }} />
    const sharesName = agents.some((other) => other !== agent && other.label === label)
    return [{ key: `${org}/${team}/${talkWith}`, name: label, title: `${label} · ${teamLabel}`, link, isOpen, agent, ...(sharesName ? { team: teamLabel } : {}), ...(hasUnread ? { unread } : {}) }]
  })
}
