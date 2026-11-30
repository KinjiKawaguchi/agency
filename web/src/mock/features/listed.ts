import type { MockFeature } from './feature.ts'

/**
 * A capability of the node that has no route of its own: the node says it in `about` when it is asked for by the option of the same name (`pushDevice` changes what the
 * registration routes of another feature take). The option is read by whoever it changes; this only says the capability.
 */
export function listedFeature<Key extends string>(capability: string, key: Key): MockFeature<{ [K in Key]?: boolean }, { [K in Key]?: boolean }> {
  return {
    capability,
    select: (options) => (options[key] === true ? () => undefined : undefined),
    isOwnerRoute: () => false,
    fromQuery: (query) => (query?.get(key) === '1' ? ({ [key]: true } as { [K in Key]?: boolean }) : {}),
    toQuery: (asked) => (asked[key] === true ? [[key, '1']] : []),
  }
}
