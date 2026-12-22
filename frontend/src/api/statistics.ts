import { request } from '@/api/client'
import { StatisticsResponse } from '@/gen/statistics'

export interface StatisticsParams {
  /** First month of the range, `YYYY-MM` (inclusive). */
  from: string
  /** Last month of the range, `YYYY-MM` (inclusive); at most `MAX_STATISTICS_MONTHS` months (default 12). */
  to: string
}

/** GET /statistics -- per-month rating aggregates. */
export function getStatistics({ from, to }: StatisticsParams): Promise<StatisticsResponse> {
  const query = new URLSearchParams({ from, to })
  return request(`/statistics?${query}`, {}, (bytes) => StatisticsResponse.decode(bytes))
}
