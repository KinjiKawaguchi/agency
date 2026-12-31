import { Loading, Skeleton } from '@/shared/Skeleton'
import { Item, ItemContent, ItemTitle } from '@/shared/ui/item'

/** The lines of a page while the node is asked: as many as it usually has, with a bar where the name goes. */
export function WaitingRows({ count }: { count: number }) {
  return (
    <Loading quiet>
      {Array.from({ length: count }, (_, at) => (
        <Item key={at}>
          <ItemContent>
            <ItemTitle>
              <span className="w-28 max-w-full">
                <Skeleton />
              </span>
            </ItemTitle>
          </ItemContent>
        </Item>
      ))}
    </Loading>
  )
}
