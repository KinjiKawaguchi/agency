import '@/i18n/areas/requestText'
import { MAX_MESSAGE_CHARACTERS } from '@/device/messageText'
import { DraftStorageNote, useDraftStorage } from '@/entities/draft'
import { useI18n } from '@/i18n'
import { FramedNotice } from '@/shared/ui/framed-notice'

export function AnswerDraftNotice({ hasText }: { hasText: boolean }) {
  const { t } = useI18n()
  const { isKept } = useDraftStorage()
  return hasText && !isKept ? (
    <FramedNotice className="draft-storage-note" title={t.requestText.box.draftNotStored} reason={t.requestText.box.draftStorageUnavailable} isPolite />
  ) : <DraftStorageNote hasText={hasText} />
}

export function AnswerLimitNotice({ id, over }: { id?: string; over: number }) {
  const { t, fmt } = useI18n()
  const text = t.requestText.box
  if (over <= 0) return null
  return <FramedNotice id={id} className="is-over" title={text.reduceBy(fmt.integer(over))} reason={text.characterLimit(fmt.integer(MAX_MESSAGE_CHARACTERS))} isPolite />
}
