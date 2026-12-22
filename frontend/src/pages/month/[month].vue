<script setup lang="ts">
import { computed } from 'vue'
import { useRoute, useRouter } from 'vue-router'

import MonthPicker from '@/components/Common/MonthPicker.vue'
import RecordList from '@/components/List/RecordList.vue'
import { useRecordPage } from '@/composables/useRecordPage'
import { formatMonth, isValidMonth, shiftMonth } from '@/utils/datetime'

const route = useRoute()
const router = useRouter()

const month = computed(() => String(route.params.month ?? ''))
const validMonth = computed(() => isValidMonth(month.value))
const previous = computed(() => (validMonth.value ? shiftMonth(month.value, -1) : ''))
const next = computed(() => (validMonth.value ? shiftMonth(month.value, 1) : ''))

const page = computed(() => {
  const value = Number.parseInt(String(route.query.page ?? '1'), 10)
  return Number.isFinite(value) && value > 0 ? value : 1
})

const { records, total, totalPages, loading, error, clearError } = useRecordPage({
  page,
  month,
})

function openMonth(value: string): void {
  if (isValidMonth(value)) {
    void router.push(`/month/${value}`)
  }
}

function pageLink(target: number): string {
  return `/month/${month.value}?page=${target}`
}
</script>

<template>
  <hgroup>
    <h1>{{ validMonth ? formatMonth(month) : 'Invalid month' }}</h1>
    <p>{{ total }} films watched</p>
  </hgroup>

  <nav v-if="validMonth" aria-label="Month">
    <ul class="pagination">
      <li class="pagination-prev">
        <RouterLink :to="`/month/${previous}`">« {{ formatMonth(previous) }}</RouterLink>
      </li>
      <li>
        <MonthPicker :month="month" @select="openMonth" />
      </li>
      <li class="pagination-next">
        <RouterLink :to="`/month/${next}`">{{ formatMonth(next) }} »</RouterLink>
      </li>
    </ul>
  </nav>

  <RecordList
    :records="records"
    :loading="loading"
    :error="error"
    empty-text="No films watched this month."
    :create-href="validMonth ? `/create?month=${month}` : '/create'"
    @dismiss-error="clearError"
  />

  <nav v-if="totalPages > 1" aria-label="Pagination">
    <ul class="pagination" role="group">
      <li class="pagination-prev" :class="{ disabled: page <= 1 }">
        <RouterLink v-if="page > 1" :to="pageLink(page - 1)">« Prev</RouterLink>
        <span v-else>« Prev</span>
      </li>
      <li class="active">
        <span>{{ page }} / {{ totalPages }}</span>
      </li>
      <li class="pagination-next" :class="{ disabled: page >= totalPages }">
        <RouterLink v-if="page < totalPages" :to="pageLink(page + 1)">Next »</RouterLink>
        <span v-else>Next »</span>
      </li>
    </ul>
  </nav>
</template>
