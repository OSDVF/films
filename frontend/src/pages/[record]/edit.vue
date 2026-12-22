<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'

import RecordForm from '@/components/Records/RecordForm.vue'
import type { RecordUpdateInput } from '@/api/records'
import type { Record as WatchRecord } from '@/gen/record'
import { useRecordsStore } from '@/stores/records'

const route = useRoute()
const router = useRouter()
const store = useRecordsStore()

const id = computed(() => Number.parseInt(String(route.params.record ?? ''), 10))
const record = ref<WatchRecord | null>(null)
const loading = ref(true)

onMounted(async () => {
  if (Number.isInteger(id.value) && id.value > 0) {
    record.value = await store.fetchOne(id.value)
  }
  loading.value = false
})

/** PUT: this page replaces the record entirely (unlike the in-place PATCH). */
async function save(input: RecordUpdateInput): Promise<void> {
  if (!record.value) return
  const updated = await store.update(record.value.id, input)
  if (updated) await router.push(`/${updated.id}`)
}
</script>

<template>
  <hgroup>
    <h1>Edit record</h1>
    <p>
      Replaces the whole record with <code>PUT</code>; the in-place fields use <code>PATCH</code>.
    </p>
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
