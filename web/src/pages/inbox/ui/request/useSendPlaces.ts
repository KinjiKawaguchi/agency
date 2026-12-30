import { useImperativeHandle, type Ref } from 'react'

/** Where what the key that sends would send is seen: the menu to decide, or the comments. */
export interface SendPlaces {
  /** Whether what would be sent is in view. Where it is not, the place that holds it opens, and nothing is to be sent by this press. */
  bringIntoView: (asComment: boolean) => boolean
}

interface Places {
  menuId: string
  drawerId: string
  isQuoteOnly: boolean
  openMenu: () => void
  openComments: () => void
}

/** Whether the place is open and has its box: one whose files are on their way, or did not come, shows nothing of what would be sent. */
const shows = (id: string, box: string): boolean => {
  const place = document.getElementById(id)
  return place !== null && place.querySelector(box) !== null
}

/** Tells the page's keys what the open request has in view, and opens what it has not. */
export function useSendPlaces(places: Ref<SendPlaces>, { menuId, drawerId, isQuoteOnly, openMenu, openComments }: Places): void {
  useImperativeHandle(places, () => ({
    bringIntoView: (asComment) => {
      const isInView = asComment ? shows(drawerId, '.page-composer') : shows(menuId, '.inbox-box')
      if (isInView) return !asComment || !isQuoteOnly
      if (asComment) openComments()
      else openMenu()
      return false
    },
  }))
}
