import { useRef, type CSSProperties } from 'react'
import { useI18n } from '@/i18n'
import { Content, type FrameProps } from './Content'
import { useCloseOnEscape, useFocusOnPresence, useShut } from '../model/windowKeys'
import { minimized } from '../model/windowState'
import '@/i18n/areas/talkWindow'

/**
 * On a phone: a sheet from below that stops short of the bar of the entries, over a veil that minimizes it. Minimized, it is its head alone, at the bottom right above the bars, which opens
 * the sheet again.
 */
export function Sheet(props: FrameProps & { lowest: number }) {
  const { t } = useI18n()
  const sheet = useRef<HTMLElement>(null)
  const isMinimized = props.state.presence === 'minimized'
  useCloseOnEscape(sheet, useShut(props.change, props.onChoosing), !isMinimized)
  useFocusOnPresence(sheet, isMinimized, props.takesFocus)
  if (isMinimized) {
    const style: CSSProperties = { bottom: `calc(var(--tabbar-h) + ${props.lowest}px)` }
    return (
      <section ref={sheet} tabIndex={-1} className="tw-sheet is-minimized" style={style} aria-label={t.talkWindow.name}>
        <Content {...props} layout={null} grip={null} />
      </section>
    )
  }
  return (
    <>
      <div className="tw-scrim" role="presentation" onClick={() => props.change(minimized)} />
      <section ref={sheet} tabIndex={-1} className="tw-sheet" role="dialog" aria-modal="true" aria-label={t.talkWindow.name}>
        <span className="tw-handle" aria-hidden="true" />
        <Content {...props} layout={null} grip={null} />
      </section>
    </>
  )
}
