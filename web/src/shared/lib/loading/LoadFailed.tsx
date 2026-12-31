import { useEffect, useState, type ReactNode } from 'react'
import { useI18n } from '../../../i18n'
import { Icon } from '../../../icons/Icon'
import { PlainButton } from '../../ui/plain-button'
import { servedBuild, type Served } from './servedBuild'
import './loadFailed.css'

/** A plug pulled from its socket: the picture of files that did not come. */
function Unplugged() {
  return (
    <svg className="load-failed-mark" viewBox="0 0 48 24" aria-hidden="true" fill="none" stroke="currentColor" strokeLinecap="round" strokeLinejoin="round">
      <g>
        <path className="load-failed-soft" d="M9 6v12h4a6 6 0 0 0 0-12z" />
        <path d="M2 12h7M18.2 9H22M18.2 15H22" />
      </g>
      <g>
        <path className="load-failed-soft" d="M39 6v12h-4a6 6 0 0 1 0-12z" />
        <path d="M39 12h7" />
      </g>
    </svg>
  )
}

interface LoadNoticeProps {
  className?: string | undefined
  /** The one sentence that says what happened. */
  line: string
  /** The way to ask again. */
  children: ReactNode
}

/** What stands where files did not come: the picture, one sentence and a button. */
export function LoadNotice({ className, line, children }: LoadNoticeProps) {
  return (
    <div className={className === undefined ? 'load-failed' : `load-failed ${className}`} role="alert">
      <Unplugged />
      <p>{line}</p>
      {children}
    </div>
  )
}

/** What the node serves, asked once when this is first drawn; nothing until the answer is here, so that what is said and offered is decided once. */
export function useServedBuild(): Served | undefined {
  const [served, setServed] = useState<Served>()
  useEffect(() => {
    let isGone = false
    void servedBuild().then((now) => {
      if (!isGone) setServed(now)
    })
    return () => {
      isGone = true
    }
  }, [])
  return served
}

interface LoadFailedProps {
  /** How many times in a row the files did not come. */
  failures: number
  onTryAgain: () => void
  /** What stands in the screen's place while the node is asked. */
  waiting: ReactNode
  /** Whether what did not come is a part of a page that is itself here, and not the page. */
  isPart?: boolean
}

/**
 * What stands where a screen's files did not come. It speaks of a new version only once the node is seen to serve another build than this tab runs, and of the node being out
 * of reach only when nothing answered. A second failure where the node serves the same build loads the whole page: a browser can keep a failed import, and the node answers,
 * so the page will come. The files were asked for more than once by then (`askAgain`); from here on nothing is loaded again without a press, and where no build could be told the whole page is never loaded: what is open in it would go with it.
 */
export function LoadFailed({ failures, onTryAgain, waiting, isPart = false }: LoadFailedProps) {
  const { t } = useI18n()
  const text = t.app.pageLoad
  const served = useServedBuild()
  if (served === undefined) return waiting
  const isNewer = served === 'newer'
  const line = isNewer ? text.updated : served === 'silent' ? text.unreachable : isPart ? text.partFailed : text.failed
  const press = (): void => {
    if (isNewer || (served === 'same' && failures >= 2)) window.location.reload()
    else onTryAgain()
  }
  return (
    <LoadNotice line={line}>
      <PlainButton look="outline" onClick={press}>
        {isNewer ? <Icon name="refresh" /> : null}
        {isNewer ? text.reload : text.again}
      </PlainButton>
    </LoadNotice>
  )
}
