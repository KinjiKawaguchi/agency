import { useEffect, useRef, useState, type ReactNode } from 'react'
import { useI18n } from '../i18n'
import { IconButton } from '../icons/IconButton'
import { useOnDemand } from './lib/loading'
import { partInfo } from './partInfo'
import { useToast } from './Toasts'
import '../i18n/areas/part'

/** Says once that the file did not come. */
function SaysFailed() {
  const { t } = useI18n()
  const toast = useToast()
  useEffect(() => toast(t.app.pageLoad.partFailed, 'error'), [toast, t])
  return null
}

/**
 * The ⓘ after the title of a part. It stands there from the first draw, also where its file does not come: then a press asks for the file again, and only a file that was pressed for
 * says that it did not come. Once the file is here, the mark that was pressed has the focus again and is open.
 */
export function PartAbout({ title, children }: { title: string; children: ReactNode }) {
  const { t } = useI18n()
  const { part, failures, ask } = useOnDemand(partInfo)
  const [isPressed, setPressed] = useState(false)
  const place = useRef<HTMLSpanElement>(null)
  const Info = part?.Info
  useEffect(() => ask(), [ask])
  const isOwed = isPressed && Info !== undefined
  useEffect(() => {
    // The button that was pressed is gone, and the focus with it, unless it has moved on meanwhile.
    if (!isOwed || document.activeElement !== document.body) return
    const mark = place.current?.querySelector('button')
    mark?.focus()
    mark?.click()
  }, [isOwed])
  const label = t.part.about(title)
  const press = (): void => {
    setPressed(true)
    ask()
  }
  return (
    <span ref={place} className="part-about-place">
      {Info === undefined ? <IconButton icon="info" label={label} className="part-about" onClick={press} /> : <Info label={label}>{children}</Info>}
      {isPressed && failures > 0 ? <SaysFailed /> : null}
    </span>
  )
}
