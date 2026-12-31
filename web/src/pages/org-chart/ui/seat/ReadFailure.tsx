import { useQueryClient, type QueryKey } from '@tanstack/react-query'
import { useI18n } from '@/i18n'
import { PlainButton } from '@/shared/ui/plain-button'

export function ReadFailure({ message, queryKey }: { message: string; queryKey: QueryKey }) {
  const { t } = useI18n()
  const queries = useQueryClient()
  return (
    <div className="unit-not-loaded" role="alert">
      {message}
      <PlainButton look="outline" onClick={() => void queries.invalidateQueries({ queryKey })}>
        {t.app.pageLoad.again}
      </PlainButton>
    </div>
  )
}
