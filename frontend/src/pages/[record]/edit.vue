<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'

import RecordForm from '@/components/Records/RecordForm.vue'
import type { RecordPatchInput } from '@/api/records'
import type { Record as FilmRecord } from '@/gen/record'
import { useRecordsStore } from '@/stores/records'

const route = useRoute()
const router = useRouter()
const store = useRecordsStore()

const id = computed(() => Number.parseInt(String(route.params.record ?? ''), 10))
const record = ref<FilmRecord | null>(null)
const loading = ref(true)

onMounted(async () => {
  if (Number.isInteger(id.value) && id.value > 0) {
    record.value = await store.fetchOne(id.value)
  }
  loading.value = false
})

async function save(patch: RecordPatchInput): Promise<void> {
  if (!record.value) return
  const updated = await store.patch(record.value.id, patch)
  if (updated) await router.push(`/${updated.id}`)
}
</script>

<template>
  <hgroup>
    <h1>Edit record</h1>
    <p>Update the film, its date, rating or notes.</p>
  </hgroup>

  <p v-if="loading"><span class="spinner"></span> Loading…</p>

  <RecordForm
    v-else-if="record"
    :record="record"
    :submitting="store.loading"
    @submit="save"
    @cancel="router.push(`/${record.id}`)"
  />

  <div v-else class="alert alert-error"><p>Record not found.</p></div>
</template>
