import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { IconButton } from '@/icons/IconButton'
import { SIDEBARS, useSidebar } from '@/shared/sidebar'
import { useMediaQuery } from '@/shared/useMediaQuery'

/** Below this width the inbox is a list, and a request opened from it is a screen of its own. */
export const PHONE = '(max-width: 719px)'

const Bar = ({ width, height = 14 }: { width: string; height?: number }) => <span className="skeleton" style={{ width, height }} aria-hidden="true" />

function CardShape({ lines, sub }: { lines: readonly string[]; sub: string }) {
  return (
    <div className="inbox-card inbox-card-shape">
      <span className="inbox-card-top">
        <Bar width="84px" height={20} />
        <Bar width="38px" />
      </span>
      {lines.map((width) => (
        <Bar key={width} width={width} height={16} />
      ))}
      <Bar width={sub} />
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
function GroupShape({ label, cards }: { label: string; cards: ReadonlyArray<{ lines: readonly string[]; sub: string }> }) {
  return (
    <section>
      <div className="inbox-group-shape">
        <Bar width={label} />
      </div>
      <div>
        {cards.map((card) => (
          <CardShape key={card.sub} lines={card.lines} sub={card.sub} />
        ))}
      </div>
    </section>
  )
}

/** The list as this browser left it: folded to its column of numbers, or as wide as it was. A phone has the list as a screen of its own, which does not fold. */
function useListShape() {
  const list = useSidebar(SIDEBARS.inbox)
  const isPhone = useMediaQuery(PHONE)
  return { isPhone, isFolded: list.isHidden && !isPhone, width: list.width }
}

/**
 * What stands where the inbox's list will be while the teams are read: the words the page knows stay, and each value the node has not given is a bar. The shape
 * is the real one (the heading with its buttons, the search, the kinds, a group's heading, the rows), so that nothing moves when the list takes its place, and no
 * count is drawn that was not given. It also stands while the page itself is fetched, so it is in the first script. It is silent where the open request's shape
 * beside it says that the requests are read.
 */
export function InboxSkeleton({ isSilent = false }: { isSilent?: boolean }) {
  const { t } = useI18n()
  const text = t.desk.inbox
  const { isPhone, isFolded } = useListShape()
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
            {isPhone ? null : <IconButton icon="dock" label={text.sidebar.hide} disabled />}
          </header>
          <div className="inbox-top">
            <SearchShape />
            <KindsShape />
          </div>
          <GroupShape label="30%" cards={[{ lines: ['88%', '52%'], sub: '58%' }, { lines: ['70%'], sub: '46%' }]} />
          <GroupShape label="22%" cards={[{ lines: ['94%', '66%'], sub: '52%' }]} />
        </div>
      )}
    </div>
  )
}

/**
 * The inbox's whole page before the viewer is known, or while its files come: the list as wide as it was left and the open request beside it, or on a phone the one
 * of them that the address opens.
 */
export function InboxPageSkeleton({ selected }: { selected: string | undefined }) {
  const { isPhone, isFolded, width } = useListShape()
  const hasList = !isPhone || selected === undefined
  const hasItem = !isPhone || selected !== undefined
  return (
    <div className="desk" data-screen={isPhone ? (hasList ? 'list' : 'detail') : undefined} data-list={isFolded ? 'hidden' : undefined}>
      {hasList ? (
        <div className="desk-pile" style={isPhone || isFolded ? undefined : { width }}>
          <InboxSkeleton isSilent={hasItem} />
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
