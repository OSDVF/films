import { request } from '@/api/client'
import {
  DeleteRecordResponse,
  ListRecordsResponse,
  Record,
  RecordMinified,
  RecordPatch,
} from '@/gen/record'

/**
 * Shape used when creating or fully replacing a record (server assigns `id`).
 * On top of the generated proto {@link Record} type, it has a required `date`
 * and omits the server-assigned `id`.
 */
export type RecordInput = Omit<Record, 'id' | 'date'> & { date: Date }

/**
 * Shape used for partial updates; omitted fields are left untouched.
 * Mapped type derived from `Record` (everything except the server-assigned `id`),
 * so it stays in sync with the proto schema automatically.
 */
export type RecordPatchInput = Partial<Omit<Record, 'id'>>

/**
 * GET /record -- list every watch recording, newest first.
 * The backend returns `RecordMinified` (no description) to save bandwidth.
 */
export function listRecords(): Promise<RecordMinified[]> {
  return request('/record', {}, (bytes) => ListRecordsResponse.decode(bytes).records)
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
export function updateRecord(id: number, input: RecordInput): Promise<Record> {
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
