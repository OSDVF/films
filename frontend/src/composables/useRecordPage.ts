import { computed, ref, watch, type Ref } from 'vue'

import { useRecordsStore } from '@/stores/records'

export interface RecordPageOptions {
  /** 1-based page to load. */
  page: Ref<number>
  /** Optional `YYYY-MM` filter (UTC). */
  month?: Ref<string | undefined>
  pageSize?: number
}

/**
 * Shared pagination logic for the page- and month-based record lists: keeps
 * the records store in sync with the current page/month and exposes the
 * reactive state the pages render.
 */
export function useRecordPage({ page, month, pageSize = 20 }: RecordPageOptions) {
  const store = useRecordsStore()
  const size = ref(pageSize)

  watch(
    [page, () => month?.value],
    () => {
      void store.fetchAll(Math.max(1, page.value), size.value, month?.value)
    },
    { immediate: true },
  )

  return {
    records: computed(() => store.records),
    total: computed(() => store.total),
    totalPages: computed(() => Math.max(1, store.totalPages)),
    loading: computed(() => store.loading),
    error: computed(() => store.error),
    clearError: () => store.clearError(),
  }
}
