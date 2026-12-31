import { Component, lazy, Suspense, useEffect, useState, useSyncExternalStore, type ComponentProps, type ComponentType, type LazyExoticComponent, type ReactElement, type ReactNode } from 'react'
import { Loading, Skeleton } from '../Skeleton'
import { fetchPageIcons } from '@/icons/pageIcons'
import { askAgain } from './loading/askAgain'
import { LoadFailed } from './loading/LoadFailed'
import type { LoadOnce } from './loadOnce'

export { loadOnce } from './loadOnce'

/** The page's own files could not be fetched: not the page failing to draw, which is not this module's to catch. */
class PageLoadError extends Error {
  constructor(readonly reason: unknown) {
    super('The page could not be loaded')
  }
}

interface BoundaryProps {
  /** What is drawn, asked for each time it is drawn, so that a retry draws the page it has just asked for again. */
  children: () => ReactNode
  /** Makes the page fetchable again: a failed fetch is remembered by the component that made it. */
  onRetry: () => void
  /** What stands in the page's place while the node is asked what it serves. */
  waiting: ReactNode
}

class LoadFailure extends Component<BoundaryProps, { error: unknown; failures: number }> {
  state = { error: null as unknown, failures: 0 }

  static getDerivedStateFromError(error: unknown): { error: unknown } {
    return { error }
  }

  componentDidCatch(error: unknown): void {
    if (error instanceof PageLoadError) this.setState((now) => ({ failures: now.failures + 1 }))
  }

  render(): ReactNode {
    const { error, failures } = this.state
    if (error === null) return this.props.children()
    // What is not a failure to fetch the page (the page drew badly) goes on up, to whoever catches it.
    if (!(error instanceof PageLoadError)) throw error
    return (
      <LoadFailed
        failures={failures}
        waiting={this.props.waiting}
        onTryAgain={() => {
          this.props.onRetry()
          this.setState({ error: null })
        }}
      />
    )
  }
}

/** The shape of a page nothing is known of: a title and a block. */
function PageSkeleton() {
  return (
    <Loading>
      <Skeleton kind="title" />
      <Skeleton />
    </Loading>
  )
}

/** Whether a page's files are here, and who is told once they are. */
function arrivalOfPage() {
  const waiting = new Set<() => void>()
  let isHere = false
  return {
    has: (): boolean => isHere,
    tell: (): void => {
      isHere = true
      for (const one of waiting) one()
    },
    subscribe: (one: () => void): (() => void) => {
      waiting.add(one)
      return () => void waiting.delete(one)
    },
  }
}

/**
 * A page that is fetched when it is first opened, not with every page: the script of a page nobody has opened is not downloaded,
 * parsed, or run. While it comes, `Waiting` stands in its place (a skeleton, as any region that is waiting on something). Both take the
 * props of the page. Files that do not come are asked for again by themselves while the page is wanted (`askAgain`). A page that cannot be fetched says so (`LoadFailed`), and a try again fetches it through a new lazy
 * component, since `React.lazy` keeps the failure it had. The drawings of the pages' icons are a file of their own (icons/pageIcons.ts), which a page asks for and does not wait for.
 *
 * It is drawn again by itself when the page has come (`arrival`): React alone holds what replaces a skeleton back until the skeleton has stood for 300 ms.
 *
 * A page whose files were fetched ahead (`loadOnce`) and are here when it is opened is drawn at once: `React.lazy` would draw the skeleton first even then.
 */
export function lazyPage<Page extends ComponentType<any>>(load: (() => Promise<{ default: Page }>) & Partial<Pick<LoadOnce<{ default: Page }>, 'now'>>, Waiting: ComponentType<any> = PageSkeleton): (props: ComponentProps<Page>) => ReactElement {
  const arrival = arrivalOfPage()
  let standing = 0
  const fetchPage = (): LazyExoticComponent<Page> =>
    lazy(() => {
      // Asked for again where an earlier request failed, and not waited for: a page stands without its icons rather than not at all.
      void fetchPageIcons().catch(() => undefined)
      const page = askAgain(load, () => standing > 0).catch((reason: unknown) => {
        // Nobody is told of a failure while the page is not open: it is fetched anew when it is opened again.
        if (standing === 0) Lazy = fetchPage()
        throw new PageLoadError(reason)
      })
      // Told after `lazy` has taken the page: `lazy` listens to this promise as soon as it is returned, and what listens later is called later.
      queueMicrotask(() => void page.then(arrival.tell, () => undefined))
      return page
    })
  let Lazy = fetchPage()
  return function LazyPage(props) {
    useSyncExternalStore(arrival.subscribe, arrival.has)
    // Settled as the page is opened: another component in its place later would draw the page anew and lose what was typed in it.
    const [here] = useState(() => load.now?.())
    useEffect(() => {
      standing += 1
      if (here !== undefined) void fetchPageIcons().catch(() => undefined)
      return () => {
        standing -= 1
      }
    }, [here])
    return (
      <LoadFailure
        waiting={<Waiting {...props} />}
        onRetry={() => {
          Lazy = fetchPage()
        }}
      >
        {() => {
          const Opened: ComponentType<any> = here?.default ?? Lazy
          return (
            <Suspense fallback={<Waiting {...props} />}>
              <Opened {...props} />
            </Suspense>
          )
        }}
      </LoadFailure>
    )
  }
}
