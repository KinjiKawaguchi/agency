import { Component, lazy, Suspense, useSyncExternalStore, type ComponentProps, type ComponentType, type ReactElement, type ReactNode } from 'react'
import { Loading, Skeleton } from '../Skeleton'
import { LoadFailed } from './LoadFailed'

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
 * A load that is asked for once: whoever asks while the files come, or after, gets the one load. The build tool waits for a page's styles only in the call that
 * asks for them first, so a second call of `import()` could draw the page before they are there. A load that failed is forgotten, so that the next asks again.
 */
export function loadOnce<Loaded>(load: () => Promise<Loaded>): () => Promise<Loaded> {
  let asked: Promise<Loaded> | undefined
  return () => {
    asked ??= load().catch((reason: unknown) => {
      asked = undefined
      throw reason
    })
    return asked
  }
}

/**
 * A page that is fetched when it is first opened, not with every page: the script of a page nobody has opened is not downloaded,
 * parsed, or run. While it comes, `Waiting` stands in its place (a skeleton, as any region that is waiting on something). Both take the
 * props of the page. A page that cannot be fetched says so (`LoadFailed`), and a try again fetches it through a new lazy
 * component, since `React.lazy` keeps the failure it had.
 *
 * It is drawn again by itself when the page has come (`arrival`): React alone holds what replaces a skeleton back until the skeleton has stood for 300 ms.
 */
export function lazyPage<Page extends ComponentType<any>>(load: () => Promise<{ default: Page }>, Waiting: ComponentType<any> = PageSkeleton): (props: ComponentProps<Page>) => ReactElement {
  const arrival = arrivalOfPage()
  const fetchPage = () =>
    lazy(() => {
      const page = load().catch((reason: unknown) => {
        throw new PageLoadError(reason)
      })
      // Told after `lazy` has taken the page: `lazy` listens to this promise as soon as it is returned, and what listens later is called later.
      queueMicrotask(() => void page.then(arrival.tell, () => undefined))
      return page
    })
  let Lazy = fetchPage()
  return function LazyPage(props) {
    useSyncExternalStore(arrival.subscribe, arrival.has)
    return (
      <LoadFailure
        waiting={<Waiting {...props} />}
        onRetry={() => {
          Lazy = fetchPage()
        }}
      >
        {() => (
          <Suspense fallback={<Waiting {...props} />}>
            <Lazy {...(props as ComponentProps<Page>)} />
          </Suspense>
        )}
      </LoadFailure>
    )
  }
}
