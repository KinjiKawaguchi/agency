import type { ReactNode } from 'react'
import type { TeamRequest } from '@/api/teamview'
import { modelOf, PageFrame, type PlaceBox, type PageBinding } from '@/entities/explanation'
import { PagePins } from './PagePins'
import './page.css'
import type { PlacedPost } from './posts'

interface PageMainProps {
  request: TeamRequest
  author: string
  binding: PageBinding
  /** The comments about the page's places, and where the places are: their pins are drawn over the page. */
  posts: readonly PlacedPost[]
  boxes: readonly PlaceBox[] | undefined
  marked: string | undefined
  onMark: (key: string | undefined) => void
  onPin: (key: string, place: string) => void
  composer: ReactNode
}

/** The request's page in the open request's main area, joined to its header, with the comments' pins over it. It is loaded with the page: a request without one never loads it. */
export default function PageMain({ request, author, binding, posts, boxes, marked, onMark, onPin, composer }: PageMainProps) {
  const page = modelOf(request.explanation)?.page
  if (page === undefined) return null
  const pins = boxes === undefined ? null : <PagePins posts={posts} boxes={boxes} marked={marked} onMark={onMark} onOpen={onPin} />
  return <PageFrame author={author} html={page.html} fallback={page.fallback} binding={binding} isMain overlay={<>{pins}{composer}</>} />
}
