<script setup lang="ts">
import { computed } from 'vue'

const props = defineProps<{ rating: number }>()

const stars = computed(() => Array.from({ length: 5 }, (_, index) => index < props.rating))
</script>

<template>
  <span class="rating" :aria-label="`Rating ${rating} of 5`" :title="`${rating} / 5`">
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
