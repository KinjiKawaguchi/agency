import { ApiError } from '@/api/errors'
import { failureText } from '@/api/failure'
import { SignInExpiredError } from '@/api/session'
import { useI18n } from '@/i18n'
import { LoadNotice } from '@/shared/lib/loading'
import { PlainButton } from '@/shared/ui/plain-button'

/** What stands where the node did not give what a page shows: the plug out of its socket, why in one sentence, and a way to read it again. */
export function ReadFailed({ error, onRetry, refused, className }: { error?: Error; onRetry: () => void; refused?: string; className?: string }) {
  const { t } = useI18n()
  const isAnswered = error instanceof ApiError || error instanceof SignInExpiredError
  const line = isAnswered ? failureText(t, error) : t.app.pageLoad.unreachable
  return (
    <LoadNotice className={className} line={line === t.app.refused ? refused ?? line : line}>
      <PlainButton look="outline" onClick={onRetry}>
        {t.app.pageLoad.again}
      </PlainButton>
    </LoadNotice>
  )
}
