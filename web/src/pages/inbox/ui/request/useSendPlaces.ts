import { useImperativeHandle, type Ref } from 'react'
import { sendButtonOf } from '../decide/actions'

/** Where what the key that sends would send is seen: the menu to decide, or the comments. */
export interface SendPlaces {
  /** Open the composer so the viewer can read the words before the next press. */
  bringIntoView: (asComment: boolean) => void
  /** Activate the send control if its composer is in view. */
  sendIfVisible: (asComment: boolean) => 'hidden' | 'unavailable' | 'handled'
}

interface Places {
  menuId: string
  drawerId: string
  isQuoteOnly: boolean
  openMenu: () => void
  openComments: () => void
}

/** Tells the page's keys what the open request has in view, and opens what it has not. */
export function useSendPlaces(places: Ref<SendPlaces>, { menuId, drawerId, isQuoteOnly, openMenu, openComments }: Places): void {
  useImperativeHandle(places, () => ({
    bringIntoView: (asComment) => {
      if (asComment) openComments()
      else openMenu()
    },
    sendIfVisible: (asComment) => {
      const place = document.getElementById(asComment ? drawerId : menuId)
      const box = place?.querySelector(asComment ? '.page-composer' : '.inbox-box')
      if (!box) return 'hidden'
      if (asComment && isQuoteOnly) return 'handled'
      const button = sendButtonOf(box)
      if (!button) return 'unavailable'
      button.click()
      return 'handled'
    },
  }))
}
