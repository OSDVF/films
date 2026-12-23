<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'

import { getStatistics } from '@/api/statistics'
import ErrorAlert from '@/components/Common/ErrorAlert.vue'
import RatingHistogram from '@/components/Common/RatingHistogram.vue'
import RecordList from '@/components/List/RecordList.vue'
import type { MonthlyStatistics } from '@/gen/statistics'
import { useRecordsStore } from '@/stores/records'
import { currentMonth, formatMonth } from '@/utils/datetime'
import { errorMessage } from '@/utils/errors'

const store = useRecordsStore()
const month = currentMonth()
const monthLabel = formatMonth(month)

const stats = ref<MonthlyStatistics | null>(null)
const statsLoading = ref(true)
const statsError = ref<string | null>(null)

onMounted(async () => {
  await store.fetchAll(1, 5)
  try {
    const response = await getStatistics({ from: month, to: month })
    stats.value = response.months[0] ?? null
  } catch (err) {
    statsError.value = errorMessage(err)
  } finally {
    statsLoading.value = false
  }
})

const monthTotal = computed(() => stats.value?.total ?? 0)
const monthAverage = computed(() =>
  stats.value && stats.value.total > 0 ? stats.value.averageRating.toFixed(1) : '–',
)
</script>

<template>
  <hgroup>
    <h1>Dashboard</h1>
  </hgroup>

  <p>
    <RouterLink to="/create" role="button" class="btn btn-primary">
      <i-mdi-plus /> New record
    </RouterLink>
  </p>

  <div class="row">
    <article class="col-12 col-md-4">
      <header>Library</header>
      <p>
        <strong>{{ store.total }}</strong> films watched
      </p>
      <footer><RouterLink to="/list/1">All records</RouterLink></footer>
    </article>

    <article class="col-12 col-md-4">
      <header>{{ monthLabel }}</header>
      <p>
        <strong>{{ monthTotal }}</strong> films this month
      </p>
      <p>Average rating: {{ monthAverage }}</p>
      <footer><RouterLink :to="`/month/${month}`">Open month</RouterLink></footer>
    </article>

    <article class="col-12 col-md-4">
      <header>Ratings this month</header>
      <p v-if="statsLoading"><span class="spinner"></span> Loading…</p>
      <ErrorAlert v-else-if="statsError" :message="statsError" @dismiss="statsError = null" />
      <RatingHistogram v-else-if="stats" :histogram="stats.ratingHistogram" />
      <p v-else><em>No statistics available.</em></p>
    </article>
  </div>

  <h2>Recent watches</h2>
  <RecordList
    :records="store.records"
    :loading="store.loading"
    :error="store.error"
    empty-text="No films recorded yet."
    @dismiss-error="store.clearError()"
  />
</template>
