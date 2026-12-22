<script setup lang="ts">
import RecordRow from '@/components/List/RecordRow.vue'
import type { RecordMinified } from '@/gen/record'

withDefaults(
  defineProps<{
    records: RecordMinified[]
    loading?: boolean
    error?: string | null
    emptyText?: string
  }>(),
  { loading: false, error: null, emptyText: 'No records yet.' },
)
</script>

<template>
  <p v-if="loading"><span class="spinner"></span> Loading…</p>
  <div v-else-if="error" class="alert alert-error">
    <p>{{ error }}</p>
  </div>
  <table v-else-if="records.length" class="table-striped table-hover">
    <thead>
      <tr>
        <th>Film</th>
        <th>Watched</th>
        <th>Rating</th>
      </tr>
    </thead>
    <tbody>
      <RecordRow v-for="record in records" :key="record.id" :record="record" />
    </tbody>
  </table>
  <p v-else>
    <em>{{ emptyText }}</em>
  </p>
</template>
