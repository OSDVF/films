import { request } from '@/api/client'
import { DeleteRecordResponse, ListRecordsResponse, Record, RecordPatch } from '@/gen/record'

/**
 * Shape used when creating a record (the server assigns `id` and `version`).
 * On top of the generated proto {@link Record} type, it has a required `date`.
 */
export type RecordInput = Omit<Record, 'id' | 'date' | 'version'> & { date: Date }

/**
 * Shape used when fully replacing a record. `version` is the stored version
 * the update expects (optimistic concurrency).
 */
export type RecordUpdateInput = RecordInput & { version: number }

/**
 * Shape used for partial updates; omitted fields are left untouched.
 * Mapped type derived from `Record`, so it stays in sync with the proto
 * schema automatically. `version` is required: it is the stored version the
 * patch expects (optimistic concurrency).
 */
export type RecordPatchInput = Partial<Omit<Record, 'id' | 'version'>> & { version: number }

/** Query parameters accepted by {@link listRecords}. */
export interface ListRecordsParams {
  /** 1-based page number (backend default: 1). */
  page?: number
  /** Records per page, 1..=100 (backend default: 20). */
  pageSize?: number
  /** Only records watched in this month (`YYYY-MM`, UTC). */
  month?: string
}

/**
 * GET /record -- one page of watch recordings, newest first.
 * The backend returns `RecordMinified` items (no description) plus the total
 * record count and the page that was served.
 */
export function listRecords(params: ListRecordsParams = {}): Promise<ListRecordsResponse> {
  const query = new URLSearchParams()
  if (params.page !== undefined) query.set('page', String(params.page))
  if (params.pageSize !== undefined) query.set('page_size', String(params.pageSize))
  if (params.month !== undefined) query.set('month', params.month)
  const qs = query.toString()
  return request(`/record${qs ? `?${qs}` : ''}`, {}, (bytes) => ListRecordsResponse.decode(bytes))
}

/**
 * GET /record/{id} -- fetch a single recording.
 */
export function getRecord(id: number): Promise<Record> {
  return request(`/record/${id}`, {}, (bytes) => Record.decode(bytes))
}

/**
 * POST /record -- create a recording; the returned record carries its id.
 */
export function createRecord(input: RecordInput): Promise<Record> {
  const body = Record.encode(Record.fromPartial({ ...input, id: 0 })).finish()
  return request('/record', { method: 'POST', body }, (bytes) => Record.decode(bytes))
}

/**
 * PUT /record/{id} -- replace a recording entirely.
 */
export function updateRecord(id: number, input: RecordUpdateInput): Promise<Record> {
  const body = Record.encode(Record.fromPartial({ ...input, id })).finish()
  return request(`/record/${id}`, { method: 'PUT', body }, (bytes) => Record.decode(bytes))
}

/**
 * PATCH /record/{id} -- update only the provided fields.
 */
export function patchRecord(id: number, patch: RecordPatchInput): Promise<Record> {
  const body = RecordPatch.encode(RecordPatch.fromPartial(patch)).finish()
  return request(`/record/${id}`, { method: 'PATCH', body }, (bytes) => Record.decode(bytes))
}

/**
 * DELETE /record/{id} -- remove a recording.
 */
export async function deleteRecord(id: number): Promise<boolean> {
  const response = await request(`/record/${id}`, { method: 'DELETE' }, (bytes) =>
    DeleteRecordResponse.decode(bytes),
  )
  return response.deleted
}
