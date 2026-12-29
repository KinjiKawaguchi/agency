import { useEffect } from 'react'
import type { NavCount } from '@/shared/lib/navCount'
import { useWaitingClaims } from './approvals/useWaitingClaims'

/** Reads, once a minute, how many people wait to join, and tells it to the main menu, which has the number on every page. It draws nothing, and is a file of its own that comes after the page. */
export default function JoinCount({ onCount }: { onCount: (count: NavCount) => void }) {
  const waiting = useWaitingClaims({ as: 'menu' })
  const count = waiting.status === 'read' ? waiting.claims.length : undefined
  const other = waiting.status === 'loading' || waiting.status === 'none' ? waiting.status : 'unreadable'
  useEffect(() => onCount(count === undefined ? { status: other } : { status: 'known', count }), [count, other, onCount])
  return null
}
