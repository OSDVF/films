import { defineStore } from 'pinia'
import { computed, ref } from 'vue'

import { ApiError } from '@/api/client'
import type { RecordInput, RecordPatchInput, RecordUpdateInput } from '@/api/records'
import {
  createRecord,
  deleteRecord,
  getRecord,
  listRecords,
  patchRecord,
  updateRecord,
} from '@/api/records'
import type { Record as FilmRecord, RecordMinified } from '@/gen/record'

/**
 * Application logic for film watch recordings: loads them from the REST API
 * (protobuf payloads) and keeps the local cache in sync after each mutation.
 * There is intentionally no UI bound to this store yet.
 */
export const useRecordsStore = defineStore('records', () => {
  // The list endpoint returns the minified projection; full records returned
  // by mutations are assignable to it and keep the cache consistent.
  const records = ref<RecordMinified[]>([])
  const total = ref(0)
  const page = ref(1)
  const pageSize = ref(20)
  const loading = ref(false)
  const error = ref<string | null>(null)

  const isEmpty = computed(() => records.value.length === 0)
  const totalPages = computed(() => Math.ceil(total.value / pageSize.value))

  /** Load one page of recordings, replacing the local cache. */
  async function fetchAll(pageNumber = 1, perPage = pageSize.value, month?: string): Promise<void> {
    await run(async () => {
      const response = await listRecords({ page: pageNumber, pageSize: perPage, month })
      records.value = response.records
      total.value = response.total
      page.value = response.page
      pageSize.value = response.pageSize
    })
  }

  /** Load a single recording without touching the cached list. */
  async function fetchOne(id: number): Promise<FilmRecord | null> {
    try {
      return await getRecord(id)
    } catch (err) {
      error.value = toMessage(err)
      return null
    }
  }

  /** Create a recording and append it to the local cache. */
  async function create(input: RecordInput): Promise<FilmRecord | null> {
    let created: FilmRecord | null = null
    await run(async () => {
      created = await createRecord(input)
      records.value = [created, ...records.value]
    })
    return created
  }

  /** Fully replace a recording in the local cache. */
  async function update(id: number, input: RecordUpdateInput): Promise<FilmRecord | null> {
    let updated: FilmRecord | null = null
    await run(async () => {
      const next = await updateRecord(id, input)
      updated = next
      records.value = records.value.map((record) => (record.id === id ? next : record))
    })
    return updated
  }

  /** Apply a partial update to a recording in the local cache. */
  async function patch(id: number, patch: RecordPatchInput): Promise<FilmRecord | null> {
    let updated: FilmRecord | null = null
    await run(async () => {
      const next = await patchRecord(id, patch)
      updated = next
      records.value = records.value.map((record) => (record.id === id ? next : record))
    })
    return updated
  }

  /** Delete a recording and drop it from the local cache. */
  async function remove(id: number): Promise<boolean> {
    let deleted = false
    await run(async () => {
      deleted = await deleteRecord(id)
      if (deleted) {
        records.value = records.value.filter((record) => record.id !== id)
      }
    })
    return deleted
  }

  /** Clear any lingering error message. */
  function clearError(): void {
    error.value = null
  }

  // --- internals ------------------------------------------------------------

  async function run(action: () => Promise<void>): Promise<void> {
    loading.value = true
    error.value = null
    try {
      await action()
    } catch (err) {
      error.value = toMessage(err)
    } finally {
      loading.value = false
    }
  }

  function toMessage(err: unknown): string {
    return err instanceof ApiError || err instanceof Error ? err.message : 'unexpected error'
  }

  return {
    records,
    total,
    page,
    pageSize,
    totalPages,
    loading,
    error,
    isEmpty,
    fetchAll,
    fetchOne,
    create,
    update,
    patch,
    remove,
    clearError,
  }
})
