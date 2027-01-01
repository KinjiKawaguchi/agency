import { chatFailureText } from '@/api/failure'
import { useI18n } from '@/i18n'
import { LoadNotice } from '@/shared/lib/loading'
import { PlainButton } from '@/shared/ui/plain-button'

/** What stands where the node did not give what a page shows: the plug out of its socket, why in one sentence, and a way to read it again. */
export function ReadFailed({ error, onRetry, refused, className }: { error?: Error; onRetry: () => void; refused?: string; className?: string }) {
  const { t } = useI18n()
  const line = error === undefined ? t.app.pageLoad.unreachable : chatFailureText(t, error)
  return (
    <LoadNotice className={className} line={line === t.app.refused ? refused ?? line : line}>
      <PlainButton look="outline" onClick={onRetry}>
        {t.app.pageLoad.again}
      </PlainButton>
    </LoadNotice>
  )
}
