import type { PlaceBox } from '@/entities/explanation'

export interface QuotePoint {
  left: number
  bottom: number
}

interface Size {
  width: number
  height: number
}

/** The whole action fits inside both its section and the viewport of the page's frame. */
export function quotePosition({ left, bottom }: QuotePoint, box: PlaceBox, frame: Size, button: Size): { left: number; top: number } | undefined {
  const minLeft = Math.max(0, box.left)
  const minTop = Math.max(0, box.top)
  const maxLeft = Math.min(frame.width, box.left + box.width) - button.width
  const maxTop = Math.min(frame.height, box.top + box.height) - button.height
  if (button.width <= 0 || button.height <= 0 || maxLeft < minLeft || maxTop < minTop) return undefined
  return {
    left: Math.max(minLeft, Math.min(maxLeft, left)),
    top: Math.max(minTop, Math.min(maxTop, bottom + 8)),
  }
}
