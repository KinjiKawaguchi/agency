import { createMockTelemetry, type KeptSample } from '../telemetry.ts'
import type { MockFeature } from './feature.ts'

/** A client's report of how long its calls took (`POST /api/telemetry`): taken by every node, and kept for a test to read. It is not a capability of the node. */
export const telemetryFeature: MockFeature<object, object, { telemetry: () => readonly KeptSample[] }> = {
  select: () => {
    const mock = createMockTelemetry()
    return { answer: (request, url, context) => mock.handle(request, url, () => context.readWrite(request)), api: { telemetry: mock.kept } }
  },
  // The owner reports: a hosted member sends none.
  isOwnerRoute: (pathname) => pathname === '/api/telemetry',
  fromQuery: () => ({}),
  toQuery: () => [],
}
