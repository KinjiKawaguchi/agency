import { useEffect, useRef, type CSSProperties } from 'react'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { PlainButton } from '@/shared/ui/plain-button'
import '@/i18n/areas/talkWindow'

interface PillProps {
  style: CSSProperties
  /** The window was just closed with the keyboard on it, so the focus is not lost with the button: it goes to the tab. */
  takesFocus: boolean
  onPress: () => void
}

/** The small round tab at the bottom right that is left after the window was closed (or before it was ever opened): it says only "Talk", and pressing it opens the window as it was. */
export function Pill({ style, takesFocus, onPress }: PillProps) {
  const { t } = useI18n()
  const tab = useRef<HTMLButtonElement>(null)
  useEffect(() => {
    if (takesFocus) tab.current?.focus()
  }, [takesFocus])
  return (
    <PlainButton look="bare" className="tw-pill" ref={tab} style={style} onClick={onPress}>
      {/* The tab says its word: the drawing beside it is not its name. */}
      <span className="tw-pill-mark" aria-hidden="true">
        <Icon name="chat" />
      </span>
      <span>{t.talkWindow.name}</span>
    </PlainButton>
  )
}
