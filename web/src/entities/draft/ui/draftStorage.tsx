import { createContext, useCallback, useContext, useSyncExternalStore } from 'react'
import { useI18n } from '@/i18n'
import type { Drafts } from '../model/drafts'
import { changeDrafts, keptDrafts, NO_DRAFTS, onDraftsChange, type DraftStorage } from '../model/keptDrafts'

const WORKING: DraftStorage = { isKept: true, isUnreadable: false }
const DraftStorageContext = createContext<DraftStorage>(WORKING)
export const DraftStorageProvider = DraftStorageContext.Provider
export const useDraftStorage = (): DraftStorage => useContext(DraftStorageContext)

export type ChangeDrafts = (how: (drafts: Drafts) => Drafts) => void

/** The drafts of an account, and the way to change them: that one stays the account's own, also once the page or its viewer has gone. None while the account is not read yet. */
export function useStoredDrafts(account: string | undefined): [Drafts, ChangeDrafts, DraftStorage] {
  const kept = useSyncExternalStore(onDraftsChange, () => (account === undefined ? NO_DRAFTS : keptDrafts(account)))
  const change = useCallback<ChangeDrafts>((how) => {
    if (account !== undefined) changeDrafts(account, how)
  }, [account])
  return [kept.drafts, change, kept]
}

/**
 * One quiet line under a field about how its draft stands in the tab's storage. While the field holds text and the last write failed, the draft is lost with the tab (a reload to sign in
 * again would lose it). While the field is empty and the stored value could not be read, writing a new draft replaces it. Typing and sending are never held back.
 */
export function DraftStorageNote({ hasText }: { hasText: boolean }) {
  const { t } = useI18n()
  const { isKept, isUnreadable } = useDraftStorage()
  const words = hasText ? (isKept ? undefined : t.desk.draftNotKept) : isUnreadable ? t.desk.draftUnreadable : undefined
  return words === undefined ? null : (
    <p className="hint draft-storage-note" role="status">
      {words}
    </p>
  )
}
