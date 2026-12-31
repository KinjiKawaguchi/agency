import { useI18n } from '@/i18n'
import { IconButton } from '@/icons/IconButton'
import { LoadNotice, onDemand } from '@/shared/lib/loading'
import { NarrowMenu } from '@/shared/ui/narrow-menu'
import { PlainButton } from '@/shared/ui/plain-button'
import type { FilterProps } from '@/features/conversation-list'
import '@/i18n/areas/talk'

const tree = onDemand(() => import('./TalkFilterTree'))

/** The button at the end of the heading, with the tree behind it. */
export function Narrow(props: FilterProps) {
  const { t } = useI18n()
  const count = props.chosen.length
  const label = count === 0 ? t.talk.head.narrow : t.talk.head.narrowCount(count)
  if (props.isLoading) return <IconButton icon="filter" label={label} className="narrow-button" disabled />
  return (
    <NarrowMenu
      icon="filter"
      label={label}
      isOn={count > 0}
      part={tree}
      failed={(_, onTryAgain) => (
        <LoadNotice line={t.app.pageLoad.partFailed}>
          <PlainButton look="outline" onClick={onTryAgain}>
            {t.app.pageLoad.again}
          </PlainButton>
        </LoadNotice>
      )}
    >
      {({ TalkFilterTree }) => <TalkFilterTree {...props} />}
    </NarrowMenu>
  )
}
