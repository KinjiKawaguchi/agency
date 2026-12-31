import { useEffect, useRef, useState } from 'react'
import { useI18n } from '../../i18n'
import { IconButton } from '../../icons/IconButton'
import '../../i18n/areas/copyCommand'
import './command.css'

/** How long the button says that the command was copied, in ms. */
const SAID = 1600

/** A command to paste into a terminal, or another text to take along whole: on one line, which scrolls sideways where it does not fit, with the button that copies it. That it was copied is said only once it was. */
export function Command({ children, copy, autoFocus = false }: { children: string; /** What its button does, where it is no command. */ copy?: string; autoFocus?: boolean }) {
  const { t } = useI18n()
  const [isCopied, setCopied] = useState(false)
  const timer = useRef<number>(undefined)
  useEffect(() => () => window.clearTimeout(timer.current), [])
  const copied = () => {
    setCopied(true)
    window.clearTimeout(timer.current)
    timer.current = window.setTimeout(() => setCopied(false), SAID)
  }
  return (
    <span className="command">
      <code>{children}</code>
      {/* A browser with no clipboard, or one that refuses it, leaves the command to be selected by hand. */}
      <IconButton icon={isCopied ? 'check' : 'copy'} label={isCopied ? t.copyCommand.copied : (copy ?? t.copyCommand.copy)} autoFocus={autoFocus} onClick={() => void navigator.clipboard?.writeText(children).then(copied, () => undefined)} />
      <span className="sr-only" role="status">
        {isCopied ? t.copyCommand.copied : null}
      </span>
    </span>
  )
}
