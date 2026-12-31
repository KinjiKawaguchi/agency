import { useEffect, type CSSProperties } from 'react'
import { printable } from '@/shared/printable'

export function validName(value: string): boolean {
  return value.trim().length > 0 && [...value].length <= 80 && printable(value) === value && !/\p{Cs}/u.test(value)
}

export function pickerPosition(box: DOMRect, wideOnPhone = false): CSSProperties {
  const { clientWidth: width, clientHeight: height } = document.documentElement
  const left = wideOnPhone && width < 720 ? 8 : Math.max(8, Math.min(box.left, width - 288))
  const up = height - box.bottom < 280 && box.top > height - box.bottom
  const room = up ? box.top : height - box.bottom
  return { left, top: up ? 'auto' : box.bottom + 5, bottom: up ? height - box.top + 5 : 'auto', maxHeight: Math.min(400, room - 12) }
}

export function useGuard(dirty: boolean) {
  useEffect(() => {
    if (!dirty) return
    const warn = (event: BeforeUnloadEvent) => {
      event.preventDefault()
      event.returnValue = true
    }
    window.addEventListener('beforeunload', warn)
    return () => window.removeEventListener('beforeunload', warn)
  }, [dirty])
}
