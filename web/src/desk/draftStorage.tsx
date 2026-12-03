import { createContext, useContext, useEffect, useState } from 'react'
import { useI18n } from '../i18n'
import { saveDrafts, type Drafts } from './drafts'

/** Whether the last write of the drafts worked, for the fields that hold one: true until a write fails. */
const DraftsKeptContext = createContext(true)
export const DraftsKeptProvider = DraftsKeptContext.Provider
export const useDraftsKept = (): boolean => useContext(DraftsKeptContext)

/** Writes the drafts whenever they change, and says whether the last write worked. */
export function useKeptDrafts(drafts: Drafts): boolean {
  const [isKept, setIsKept] = useState(true)
  useEffect(() => setIsKept(saveDrafts(drafts)), [drafts])
  return isKept
}

/**
 * One quiet line under a field whose draft could not be written to the tab's storage while the field holds text: a reload (to sign in again, say) would lose it. Sending is not held
 * back by it, since what is sent is the text in memory.
 */
export function DraftNotKept({ hasText, isKept }: { hasText: boolean; isKept: boolean }) {
  const { t } = useI18n()
  return hasText && !isKept ? (
    <p className="hint draft-not-kept" role="status">
      {t.desk.draftNotKept}
    </p>
  ) : null
}
