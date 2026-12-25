import { useEffect, useLayoutEffect, useRef, useState, type ComponentProps, type ReactNode } from 'react'
import { cn } from 'cn'
import { Icon } from '../../icons/Icon'
import { Button } from './button'
import { Spinner } from './spinner'

/** A save that ends sooner than this shows no spinner, which would only flash. */
const SPINNER_AFTER_MS = 300
/** How long the button says that it is done. */
const DONE_FOR_MS = 2000

type Status = 'idle' | 'pending' | 'success' | 'error'

interface SaveButtonProps extends Omit<ComponentProps<typeof Button>, 'children' | 'focusableWhenDisabled' | 'variant'> {
  /** The `status` of the mutation. */
  status: Status
  /** What the button says before, during and after, and when it failed: then it offers to try again, and the screen says beside it why. */
  words: Readonly<Record<Status, string>>
}

/** The face the button shows: the status, except that a short wait keeps the face it had, and a success ends by itself. A failure stays until the button is pressed again. */
function useFace(status: Status): Status {
  const [face, setFace] = useState<Status>(status === 'pending' ? 'idle' : status)
  useEffect(() => {
    if (status !== 'pending') setFace(status)
    if (status !== 'pending' && status !== 'success') return
    const timer = status === 'pending' ? setTimeout(() => setFace('pending'), SPINNER_AFTER_MS) : setTimeout(() => setFace('idle'), DONE_FOR_MS)
    return () => clearTimeout(timer)
  }, [status])
  return face
}

/** Where the last picture stood, for the next one to start from: the words differ in length, so each picture has a place of its own, and the ring of the spinner is to become the ring of the tick. */
function usePictureSlide(face: Status) {
  const faces = useRef<HTMLSpanElement>(null)
  const last = useRef<number>(undefined)
  useLayoutEffect(() => {
    const shown = faces.current?.querySelector<HTMLElement>('[aria-hidden=false]')
    const picture = shown?.querySelector('svg')
    const left = picture ? shown?.offsetLeft : undefined
    if (picture && left !== undefined && last.current !== undefined) picture.style.setProperty('--slide-from', `${last.current - left}px`)
    last.current = left
  }, [face])
  return faces
}

/** The ring of the spinner closes, and a tick is drawn in it. */
function DoneMark() {
  return (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true" className="size-4 animate-slide">
      <circle cx="12" cy="12" r="9" pathLength="1" className="origin-center -rotate-90 animate-close-ring" strokeDasharray="1" />
      <path d="M8 12.4l2.8 2.8L16 9.6" pathLength="1" className="animate-draw-tick" strokeDasharray="1" />
    </svg>
  )
}

const FACE = 'col-start-1 row-start-1 inline-flex items-center justify-center justify-self-center gap-1.5'
/** A word fades out before the next one fades in. */
const WORD = { shown: 'transition-opacity delay-(--time-touch) duration-(--time-change)', hidden: 'invisible opacity-0 transition-[opacity,visibility] duration-(--time-touch)' }
/** A picture fades in and leaves at once. The tick does not fade in: its ring takes the place of the spinner's, and is to look like the same one. */
const PICTURE = { shown: 'inline-flex transition-opacity duration-(--time-change)', hidden: 'invisible inline-flex opacity-0' }

const FAILED = 'border-destructive-text text-destructive-text hover:text-destructive-text dark:border-destructive-text animate-shake motion-reduce:animate-none'

/**
 * A button that sends something and says how it goes: a spinner while it is sent, a tick when it is done, a red outline when it failed. (Filled with red it would be the button that removes
 * something.) It cannot be pressed twice while it is sent, and it keeps the focus. All its words lie on one another, so it is as wide as the longest and what stands beside it does not move.
 */
export function SaveButton({ status, words, disabled, className, ...rest }: SaveButtonProps) {
  const face = useFace(status)
  const faces = usePictureSlide(face)
  const word = (of: Status, picture?: ReactNode) => {
    const isShown = face === of
    return (
      <span aria-hidden={!isShown} className={FACE}>
        {picture !== undefined && <span className={!isShown ? PICTURE.hidden : of === 'success' ? 'inline-flex' : PICTURE.shown}>{picture}</span>}
        <span className={isShown ? WORD.shown : WORD.hidden}>{words[of]}</span>
      </span>
    )
  }
  return (
    <>
      <Button {...rest} variant={face === 'error' ? 'outline' : 'default'} className={cn(face === 'error' && FAILED, className)} disabled={disabled || status === 'pending'} focusableWhenDisabled={status === 'pending'} aria-busy={status === 'pending'}>
        <span ref={faces} className="relative inline-grid">
          {word('idle')}
          {word('pending', <Spinner />)}
          {word('success', face === 'success' ? <DoneMark /> : <span className="size-4" />)}
          {word('error', <Icon name="refresh" />)}
        </span>
      </Button>
      <span role="status" className="sr-only">
        {face === 'pending' || face === 'success' ? words[face] : ''}
      </span>
    </>
  )
}
