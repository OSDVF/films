<script setup lang="ts">
import { useRouter } from 'vue-router'

import RecordForm from '@/components/Records/RecordForm.vue'
import type { RecordUpdateInput } from '@/api/records'
import { useRecordsStore } from '@/stores/records'

// The page lives under `[record]` for the route tree, but creation has no
// record id: expose it as /create as well.
definePage({ alias: ['/create'] })

const router = useRouter()
const store = useRecordsStore()

// Blank record for the shared form; `id`/`version` are assigned by the server.
const blank = {
  id: 0,
  name: '',
  date: new Date(),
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
    @submit="create"
    @cancel="router.push('/list/1')"
  />

  <div v-if="store.error" class="alert alert-error"><p>{{ store.error }}</p></div>
</template>
