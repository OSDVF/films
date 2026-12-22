<script setup lang="ts">
import { RouterLink } from 'vue-router'

import RatingStars from '@/components/Common/RatingStars.vue'
import { formatDate } from '@/utils/datetime'
import type { RecordMinified } from '@/gen/record'

defineProps<{ record: RecordMinified }>()
</script>

<template>
  <tr>
    <td>
      <RouterLink :to="`/${record.id}`">{{ record.name }}</RouterLink>
    </td>
    <td>{{ formatDate(record.date) }}</td>
    <td><RatingStars :rating="record.rating" /></td>
  </tr>
</template>
