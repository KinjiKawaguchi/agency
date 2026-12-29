import '@/i18n/areas/openRequest'
import { useI18n } from '@/i18n'
import { IconButton } from '@/icons/IconButton'

/** Commenting by pressing the part of the page the comment is about: on until a part is pressed, or it is pressed again. */
export function CommentModeButton({ isOn, onPress }: { isOn: boolean; onPress: () => void }) {
  const { t } = useI18n()
  const word = t.openRequest.commentMode
  return <IconButton icon="point" className="request-icon" label={word} aria-pressed={isOn} onClick={onPress} />
}
