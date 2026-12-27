import { createContext, useContext, useEffect, useRef, useState, type Dispatch, type SetStateAction } from 'react'
import { useI18n } from '@/i18n'
import { readStoredDrafts, saveDrafts, type Drafts } from '../model/drafts'

/** How the drafts of the tab stand in its storage, for the fields that hold one. */
export interface DraftStorage {
  /** The last write of the drafts worked: false once one failed, until a write works again. */
  isKept: boolean
  /** The store held a value that could not be read, and no write has replaced it yet. */
  isUnreadable: boolean
}

const WORKING: DraftStorage = { isKept: true, isUnreadable: false }
const DraftStorageContext = createContext<DraftStorage>(WORKING)
export const DraftStorageProvider = DraftStorageContext.Provider
export const useDraftStorage = (): DraftStorage => useContext(DraftStorageContext)

/**
 * The drafts of the tab, read from its storage once and written whenever they change. A stored value that could not be read is left as it is until the person writes: the first write
 * that works replaces it.
 */
export function useStoredDrafts(): [Drafts, Dispatch<SetStateAction<Drafts>>, DraftStorage] {
  const [initial] = useState(readStoredDrafts)
  const [drafts, setDrafts] = useState<Drafts>(initial.drafts)
  const [storage, setStorage] = useState<DraftStorage>({ isKept: true, isUnreadable: initial.isUnreadable })
  const isFirst = useRef(true)
  const written = useRef<Drafts | undefined>(undefined)
  useEffect(() => {
    const isOpening = isFirst.current
    isFirst.current = false
    if (isOpening && initial.isUnreadable) return
    const isKept = saveDrafts(drafts, written.current)
    written.current = drafts
    setStorage((now) => ({ isKept, isUnreadable: now.isUnreadable && !isKept }))
  }, [drafts, initial.isUnreadable])
  return [drafts, setDrafts, storage]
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
