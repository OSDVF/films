<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'

import RatingStars from '@/components/Common/RatingStars.vue'
import type { Record as FilmRecord } from '@/gen/record'
import { useRecordsStore } from '@/stores/records'
import { formatDate } from '@/utils/datetime'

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

async function remove(): Promise<void> {
  if (!record.value) return
  if (!window.confirm(`Delete "${record.value.name}"?`)) return
  if (await store.remove(record.value.id)) {
    await router.push('/list/1')
  }
}
</script>

<template>
  <p v-if="loading"><span class="spinner"></span> Loading…</p>

  <article v-else-if="record">
    <header>
      <h1>{{ record.name }}</h1>
      <p><RatingStars :rating="record.rating" /> · watched {{ formatDate(record.date) }}</p>
    </header>

    <p v-if="record.description" style="white-space: pre-line">{{ record.description }}</p>
    <p v-else><em>No notes.</em></p>

    <footer role="group">
      <RouterLink :to="`/${record.id}/edit`" role="button" class="btn btn-primary">
        <i-mdi-pencil /> Edit
      </RouterLink>
      <button class="btn btn-secondary" @click="remove"><i-mdi-trash /> Delete</button>
      <RouterLink to="/list/1" class="btn"><i-mdi-arrow-left /> Back to records</RouterLink>
    </footer>
  </article>

  <div v-else class="alert alert-error"><p>Record not found.</p></div>
</template>
