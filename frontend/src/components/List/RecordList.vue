<script setup lang="ts">
import ErrorAlert from '@/components/Common/ErrorAlert.vue'
import RecordRow from '@/components/List/RecordRow.vue'
import type { RecordMinified } from '@/gen/record'

withDefaults(
  defineProps<{
    records: RecordMinified[]
    loading?: boolean
    error?: string | null
    emptyText?: string
    /** When set, a last row with a create button links to this path. */
    createHref?: string
  }>(),
  { loading: false, error: null, emptyText: 'No records yet.' },
)

const emit = defineEmits<{ dismissError: [] }>()
</script>

<template>
  <p v-if="loading"><span class="spinner"></span> Loading…</p>
  <ErrorAlert v-else-if="error" :message="error" @dismiss="emit('dismissError')" />
  <table v-else-if="records.length || createHref" class="table-striped table-hover">
    <thead>
      <tr>
        <th>Film</th>
        <th>Watched</th>
        <th>Rating</th>
      </tr>
    </thead>
    <tbody>
      <RecordRow v-for="record in records" :key="record.id" :record="record" />
      <tr v-if="createHref">
        <td colspan="3">
          <RouterLink :to="createHref" role="button" class="btn">
            <i-mdi-plus /> Add record
          </RouterLink>
        </td>
      </tr>
    </tbody>
  </table>
  <p v-else>
    <em>{{ emptyText }}</em>
  </p>
</template>
