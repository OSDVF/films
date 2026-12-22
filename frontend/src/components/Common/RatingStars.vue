<script setup lang="ts">
import { computed } from 'vue'

import { MAX_RATING } from '@/utils/rating'

const props = defineProps<{ rating: number }>()

const stars = computed(() =>
  Array.from({ length: MAX_RATING }, (_, index) => index < props.rating),
)
</script>

<template>
  <span
    class="rating"
    :aria-label="`Rating ${rating} of ${MAX_RATING}`"
    :title="`${rating} / ${MAX_RATING}`"
  >
    <span v-for="(filled, index) in stars" :key="index" :class="{ filled }">
      {{ filled ? '★' : '☆' }}
    </span>
  </span>
</template>

<style scoped>
.rating {
  white-space: nowrap;
}
.rating .filled {
  color: var(--mu-primary, #f5a623);
}
</style>
