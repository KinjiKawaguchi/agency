import type { IconName } from '@/icons/registry'
import type { ListKind } from '../../model/kinds'

/** The icon of each kind of the list: what is asked of the viewer is an answer, or a signature. */
export const KIND_ICONS: Readonly<Record<ListKind, IconName>> = { request: 'reply', sign: 'sign' }
