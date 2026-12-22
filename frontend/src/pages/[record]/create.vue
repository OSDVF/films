<script setup lang="ts">
import { computed } from 'vue'
import { useRoute, useRouter } from 'vue-router'

import ErrorAlert from '@/components/Common/ErrorAlert.vue'
import RecordForm from '@/components/Records/RecordForm.vue'
import type { RecordUpdateInput } from '@/api/records'
import { useRecordsStore } from '@/stores/records'
import { currentMonth, isValidMonth } from '@/utils/datetime'

// The page lives under `[record]` for the route tree, but creation has no
// record id: expose it as /create as well.
definePage({ alias: ['/create'] })

const route = useRoute()
const router = useRouter()
const store = useRecordsStore()

// The + button of a month's list passes `?month=YYYY-MM`.
const initialMonth = computed(() => {
  const value = route.query.month
  return typeof value === 'string' && isValidMonth(value) ? value : undefined
})

function initialDate(): Date {
  const month = initialMonth.value
  if (!month) return new Date()
  // Keep "today" when the requested month is the current one.
  if (month === currentMonth()) return new Date()
  return new Date(`${month}-01T00:00:00.000Z`)
}

// Blank record for the shared form; `id`/`version` are assigned by the server.
const blank = {
  id: 0,
  name: '',
  date: initialDate(),
  rating: 0,
  description: '',
  version: 0,
}

async function create(input: RecordUpdateInput): Promise<void> {
  const created = await store.create({
    name: input.name,
    date: input.date,
    rating: input.rating,
    description: input.description,
  })
  if (created) await router.push(`/${created.id}`)
}
</script>

<template>
  <hgroup>
    <h1>New record</h1>
    <p>Add a film you watched.</p>
  </hgroup>

  <RecordForm
    :record="blank"
    :submitting="store.loading"
    submit-label="Create"
    :autofocus="initialMonth ? 'date' : 'name'"
    @submit="create"
    @cancel="router.push('/list/1')"
  />

  <ErrorAlert v-if="store.error" :message="store.error" @dismiss="store.clearError()" />
</template>
