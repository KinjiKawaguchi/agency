const EASE = 'cubic-bezier(0.3, 0.8, 0.3, 1)'
const WHOLE = 'inset(0 round 0)'

/** Whether a move is drawn: not where the viewer asked for stillness, nor where the browser cannot. */
const canMove = (box: HTMLElement | null): box is HTMLElement => box !== null && typeof box.animate === 'function' && !window.matchMedia('(prefers-reduced-motion: reduce)').matches

/** Where the list stands, for the screen to grow out of it and shrink back into it. */
function listPlace(): string {
  const list = document.querySelector('.desk-pile')?.getBoundingClientRect()
  if (list === undefined || list.width === 0) return WHOLE
  const [top, right, bottom, left] = [list.top, window.innerWidth - list.right, window.innerHeight - list.bottom, list.left].map((edge) => `${Math.max(0, edge)}px`)
  return `inset(${top} ${right} ${bottom} ${left} round 24px)`
}

export function grow(box: HTMLElement | null): void {
  if (!canMove(box)) return
  box.animate([{ clipPath: listPlace(), opacity: 0.4 }, { opacity: 1, offset: 0.4 }, { clipPath: WHOLE }], { duration: 420, easing: EASE })
}

export function shrink(box: HTMLElement | null, onGone: () => void): void {
  if (!canMove(box)) return onGone()
  const move = box.animate([{ clipPath: WHOLE, opacity: 1 }, { opacity: 1, offset: 0.6 }, { clipPath: listPlace(), opacity: 0 }], { duration: 320, easing: EASE, fill: 'forwards' })
  move.onfinish = onGone
}
