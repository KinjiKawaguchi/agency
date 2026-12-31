import type { DeskItem } from '@/entities/request'
import { placedOf } from '../../../model/placedComment'
import type { Place } from '@/entities/explanation'

export interface PlacedPost {
  key: string
  /** Where the post stands in the request's thread, from 0 for the oldest. */
  index: number
  /** The comment's number among those about a place, from 1 for the oldest: the number of its pin on the page. */
  number: number
  place: Place
  isMine: boolean
}

/** The posts of a request's thread that are about a place of its page, oldest first and numbered from 1. */
export function placedPostsOf(item: DeskItem, viewerId: string): readonly PlacedPost[] {
  const placed = (item.request.thread ?? [] /* stand-in-ok(optional): the node leaves the thread out when a request has none */).flatMap((message, index) => {
    const { place } = placedOf(message.text)
    return place === undefined ? [] : [{ key: `${index}-${message.at}`, index, place, isMine: message.by === viewerId }]
  })
  return placed.map((post, index) => ({ ...post, number: index + 1 }))
}

/** The id of a comment in the list, by the number of its pin. */
export const commentId = (number: number): string => `page-comment-${number}`
