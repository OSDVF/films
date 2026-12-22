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
import type { Record as WatchRecord, RecordMinified } from '@/gen/record'
import { monthOf } from '@/utils/datetime'

/**
 * Application logic for film watch recordings: loads them from the REST API
 * (protobuf payloads) and keeps the local cache in sync after each mutation.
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
  // Month of the last list request, so writes can tell whether a record still
  // belongs to the cached page.
  const monthFilter = ref<string | undefined>(undefined)

  const isEmpty = computed(() => records.value.length === 0)
  const totalPages = computed(() => Math.ceil(total.value / pageSize.value))

  /** Load one page of recordings, replacing the local cache. */
  async function fetchAll(pageNumber = 1, perPage = pageSize.value, month?: string): Promise<void> {
    monthFilter.value = month
    await run(async () => {
      const response = await listRecords({ page: pageNumber, pageSize: perPage, month })
      records.value = response.records
      total.value = response.total
      page.value = response.page
      pageSize.value = response.pageSize
    })
  }

  /** Load a single recording without touching the cached list. */
  async function fetchOne(id: number): Promise<WatchRecord | null> {
    try {
      return await getRecord(id)
    } catch (err) {
      error.value = toMessage(err)
      return null
    }
  }

  /** Create a recording and append it to the local cache. */
  async function create(input: RecordInput): Promise<WatchRecord | null> {
    let created: WatchRecord | null = null
    await run(async () => {
      created = await createRecord(input)
      records.value = [created, ...records.value]
    })
    return created
  }

  /** Fully replace a recording in the local cache. */
  async function update(id: number, input: RecordUpdateInput): Promise<WatchRecord | null> {
    let updated: WatchRecord | null = null
    await run(async () => {
      const next = await updateRecord(id, input)
      updated = next
      applyToCache(next)
    })
    return updated
  }

  /** Apply a partial update to a recording in the local cache. */
  async function patch(id: number, patch: RecordPatchInput): Promise<WatchRecord | null> {
    let updated: WatchRecord | null = null
    await run(async () => {
      const next = await patchRecord(id, patch)
      updated = next
      applyToCache(next)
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

  /**
   * Update the cached page after a write. A record that no longer belongs to
   * the active month filter is dropped (and the total adjusted); otherwise it
   * is replaced and the date-ordered list re-sorted.
   */
  function applyToCache(next: WatchRecord): void {
    if (
      monthFilter.value !== undefined &&
      (next.date === undefined || monthOf(next.date) !== monthFilter.value)
    ) {
      const previousLength = records.value.length
      records.value = records.value.filter((record) => record.id !== next.id)
      if (records.value.length < previousLength) {
        total.value = Math.max(0, total.value - 1)
      }
      return
    }

    records.value = records.value.map((record) => (record.id === next.id ? next : record))
    records.value = [...records.value].sort((a, b) => {
      const byDate = (b.date?.getTime() ?? 0) - (a.date?.getTime() ?? 0)
      return byDate !== 0 ? byDate : b.id - a.id
    })
  }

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
