import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { IconButton } from '@/icons/IconButton'
import { SIDEBARS, useSidebar } from '@/shared/sidebar'
import { useMediaQuery } from '@/shared/useMediaQuery'

/** Below this width the inbox is a list, and a request opened from it is a screen of its own. */
export const PHONE = '(max-width: 719px)'

const Bar = ({ width, height = 14 }: { width: string; height?: number }) => <span className="skeleton" style={{ width, height }} aria-hidden="true" />

function CardShape({ title, by }: { title: string; by: string }) {
  return (
    <div className="inbox-card inbox-card-shape">
      <span className="skeleton inbox-face-shape" aria-hidden="true" />
      <span className="inbox-card-words">
        <Bar width={title} />
        <Bar width={by} height={12} />
      </span>
    </div>
  )
}

// The controls of the list in the room they take, without the common parts: those come after the list, and these are in the first script. They stand while the page is fetched, and over the
// list until its controls are here.

/** The buttons that narrow and order the list, before they can be pressed. */
export const NarrowShape = () => (
  <>
    <IconButton icon="filter" disabled />
    <IconButton icon="sort" disabled />
  </>
)

export function SearchShape() {
  const text = useI18n().t.desk.inbox
  return (
    <div className="inbox-search" aria-hidden="true">
      <Icon name="search" />
      <span className="inbox-search-shape">{text.search}</span>
    </div>
  )
}

export function KindsShape() {
  const text = useI18n().t.desk.inbox
  return (
    <div className="inbox-kinds" aria-hidden="true">
      <span>{text.kinds.all}</span>
      <span>
        <Icon name="reply" />
        {text.kinds.request}
      </span>
      <span>
        <Icon name="sign" />
        {text.kinds.sign}
      </span>
    </div>
  )
}

/** A group of the list: its heading and its rows, which stand one under another with no space between. */
function GroupShape({ label, cards }: { label: string; cards: ReadonlyArray<{ title: string; by: string }> }) {
  return (
    <section>
      <div className="inbox-group-shape">
        <Bar width={label} />
      </div>
      <div className="inbox-rows">
        {cards.map((card) => (
          <CardShape key={card.title} title={card.title} by={card.by} />
        ))}
      </div>
    </section>
  )
}

/** The list as this browser left it: folded to its column of numbers, or as wide as it was. With no request open the list is the page, as it is on a phone, and it does not fold there. */
function useListShape(isNoneOpen: boolean) {
  const list = useSidebar(SIDEBARS.inbox)
  const isPhone = useMediaQuery(PHONE)
  const isAlone = isPhone || isNoneOpen
  return { isPhone, isAlone, isFolded: list.isHidden && !isAlone, width: list.width }
}

/**
 * What stands where the inbox's list will be while the teams are read: the words the page knows stay, and each value the node has not given is a bar. The shape
 * is the real one (the heading with its buttons, the search, the kinds, a group's heading, the rows), so that nothing moves when the list takes its place, and no
 * count is drawn that was not given. It also stands while the page itself is fetched, so it is in the first script. It is silent where the open request's shape
 * beside it says that the requests are read.
 */
export function InboxSkeleton({ isSilent = false, isNoneOpen }: { isSilent?: boolean; isNoneOpen: boolean }) {
  const { t } = useI18n()
  const text = t.desk.inbox
  const { isAlone, isFolded } = useListShape(isNoneOpen)
  return (
    <div role={isSilent ? undefined : 'status'} aria-busy="true">
      {isSilent ? null : <span className="sr-only">{text.loading}</span>}
      {isFolded ? (
        <div className="inbox is-folded">
          <header className="inbox-head">
            <h1 className="sr-only">{text.title}</h1>
            <IconButton icon="open" label={text.sidebar.show} disabled />
          </header>
        </div>
      ) : (
        <div className="inbox">
          <header className="inbox-head">
            <h1>
              <Icon name="inbox" />
              {text.title}
            </h1>
            <NarrowShape />
            {isAlone ? null : <IconButton icon="dock" label={text.sidebar.hide} disabled />}
          </header>
          <div className="inbox-top">
            <SearchShape />
            <KindsShape />
          </div>
          <GroupShape label="30%" cards={[{ title: '88%', by: '58%' }, { title: '70%', by: '46%' }]} />
          <GroupShape label="22%" cards={[{ title: '94%', by: '52%' }]} />
        </div>
      )}
    </div>
  )
}

/**
 * The inbox's whole page before the viewer is known, or while its files come: the list alone where the address names no request; where it names one, the list as wide as
 * it was left and the request beside it, or on a phone the request alone.
 */
export function InboxPageSkeleton({ selected }: { selected: string | undefined }) {
  const isNoneOpen = selected === undefined
  const { isPhone, isAlone, isFolded, width } = useListShape(isNoneOpen)
  const hasList = !isPhone || isNoneOpen
  const hasItem = !isNoneOpen
  return (
    <div className="desk" data-screen={isPhone ? (hasList ? 'list' : 'detail') : isNoneOpen ? 'alone' : undefined} data-list={isFolded ? 'hidden' : undefined} data-still={isNoneOpen ? undefined : ''}>
      {hasList ? (
        <div className="desk-pile" style={isAlone || isFolded ? undefined : { width }}>
          <InboxSkeleton isSilent={hasItem} isNoneOpen={isNoneOpen} />
        </div>
      ) : null}
      {hasItem ? <InboxItemSkeleton /> : null}
    </div>
  )
}

/**
 * What stands where the open request will be while the teams are read: the shape of the real one (the tags, the title, who raised it, the box with its options, the words
 * and the button, and the posts), with no word or number of it, since none has been given.
 */
export function InboxItemSkeleton() {
  const { t } = useI18n()
  return (
    <div role="status" aria-busy="true" className="inbox-item inbox-item-shape">
      <span className="sr-only">{t.desk.inbox.loading}</span>
      <div className="inbox-item-tags">
        <Bar width="64px" height={20} />
        <Bar width="84px" height={20} />
      </div>
      <Bar width="68%" height={22} />
      <Bar width="52%" height={13} />
      <div className="inbox-box">
        <Bar width="100%" height={48} />
        <Bar width="100%" height={48} />
        <Bar width="34%" height={12} />
        <Bar width="100%" height={84} />
        <Bar width="100%" height={46} />
      </div>
      <Bar width="100%" height={16} />
      <Bar width="96%" height={16} />
      <Bar width="58%" height={16} />
    </div>
  )
}
