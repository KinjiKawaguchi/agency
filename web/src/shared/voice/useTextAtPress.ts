import { useRef, type MouseEvent, type PointerEvent } from 'react'

/** A pointer press keeps the field's displayed text through the focus change before its click. A keyboard click takes the current text. */
export function useTextAtPress(text: string) {
  const pressed = useRef<string | undefined>(undefined)
  const onPointerDown = (event: PointerEvent<HTMLButtonElement>) => {
    if (event.button === 0) pressed.current = text
  }
  const onPointerCancel = () => { pressed.current = undefined }
  const textAtClick = (event: MouseEvent<HTMLButtonElement>) => {
    const atPress = event.detail > 0 ? pressed.current : undefined
    pressed.current = undefined
    return atPress ?? text
  }
  return { onPointerDown, onPointerCancel, textAtClick }
}
