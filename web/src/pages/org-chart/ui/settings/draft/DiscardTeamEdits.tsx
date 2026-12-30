import { useI18n } from '@/i18n'
import { ConfirmDialog } from '@/shared/ui/confirm-dialog'
import '@/i18n/areas/teamSettings'

/** Only leaving with edits needs the alert dialog. Keep the chart's earlier changes. */
export default function DiscardTeamEdits({ keep, discard }: { keep: () => void; discard: () => void }) {
  const { t: { teamSettings: words } } = useI18n()
  return (
    <ConfirmDialog isOpen title={words.leave} words={{ confirm: words.discard, cancel: words.cancel, pending: words.discard }}
      onConfirm={discard} isPending={false} onClose={keep}>{words.leaving}</ConfirmDialog>
  )
}
