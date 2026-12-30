import type { ReactNode } from 'react'
import type { TeamRequest } from '@/api/teamview'
import { modelOf, PageFrame, type Place, type PlaceBox, type PageBinding } from '@/entities/explanation'
import { PagePins } from './PagePins'
import { usePageQuote, QuoteButton, type PrepareQuote } from './PageQuote'
import './page.css'
import type { PlacedPost } from './posts'

interface PageMainProps {
  request: TeamRequest
  author: string
  binding: PageBinding
  places: readonly Place[] | undefined
  /** The comments about the page's places, and where the places are: their pins are drawn over the page. */
  posts: readonly PlacedPost[]
  boxes: readonly PlaceBox[] | undefined
  marked: string | undefined
  onMark: (key: string | undefined) => void
  onPin: (key: string, place: string) => void
  composer: ReactNode
  prepareQuote: PrepareQuote | undefined
}

/** The request's page in the open request's main area, joined to its header, with the comments' pins over it. It is loaded with the page: a request without one never loads it. */
export default function PageMain({ request, author, binding, places, posts, boxes, marked, onMark, onPin, composer, prepareQuote }: PageMainProps) {
  const quote = usePageQuote(binding, places, prepareQuote !== undefined)
  const page = modelOf(request.explanation)?.page
  if (page === undefined) return null
  const pins = boxes === undefined ? null : <PagePins posts={posts} boxes={boxes} marked={marked} onMark={onMark} onOpen={onPin} />
  const offer = quote.current === undefined || prepareQuote === undefined ? null : <QuoteButton quote={quote.current} boxes={boxes} prepareQuote={prepareQuote} onUse={quote.clear} />
  return <PageFrame author={author} html={page.html} fallback={page.fallback} binding={quote.binding} isMain overlay={<>{pins}{offer}{composer}</>} />
}
