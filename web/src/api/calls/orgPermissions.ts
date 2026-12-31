import type { OrgPermissions } from '../../../../bindings/OrgPermissions'
import { at } from '../routes'
import { readPermissions } from '../permissionsAnswers'
import { checked, type Transport } from './transport'

export type { OrgPermissions } from '../../../../bindings/OrgPermissions'
export type { PermissionAction } from '../../../../bindings/PermissionAction'
export type { PermissionGroup } from '../../../../bindings/PermissionGroup'
export type { PermissionGroupId } from '../../../../bindings/PermissionGroupId'
export type { PermissionRule } from '../../../../bindings/PermissionRule'
export type { PermissionLine } from '../../../../bindings/PermissionLine'
export type { PermissionUnit } from '../../../../bindings/PermissionUnit'

export type Subject = Pick<OrgPermissions, 'org' | 'version' | 'kind' | 'id'>

/** The version is checked on the reply. The node always reads its current definition. */
export const permissionsCalls = ({ get }: Transport) => ({
  permissions: async (subject: Subject, signal?: AbortSignal): Promise<OrgPermissions> => {
    const { org, kind, id } = subject
    const raw = await get<unknown>(at('GET /api/orgs/{org}/permissions/{kind}/{id}', { org, kind, id }), signal)
    return checked((value) => readPermissions(value, subject))(raw)
  },
})
