<script setup lang="ts">
import { computed } from 'vue'

const props = defineProps<{ histogram: number[] }>()

// Buckets are indexed by rating (0..5); show the best rating first.
const rows = computed(() => props.histogram.map((count, rating) => ({ rating, count })).reverse())
const max = computed(() => Math.max(1, ...props.histogram))
</script>

<template>
  <table class="table-compact">
    <tbody>
      <tr v-for="row in rows" :key="row.rating">
        <th scope="row">{{ row.rating }} ★</th>
        <td>
          <progress class="progress-primary" :value="row.count" :max="max">
            {{ row.count }}
          </progress>
        </td>
        <td>{{ row.count }}</td>
      </tr>
    </tbody>
  </table>
</template>
