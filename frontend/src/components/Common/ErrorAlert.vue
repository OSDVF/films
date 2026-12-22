<script setup lang="ts">
/** Dismissible error banner (Mucss alert). */
defineProps<{ message: string | null | undefined }>()
defineEmits<{ dismiss: [] }>()
</script>

<template>
  <div v-if="message" class="alert alert-error alert-dismissible">
    <p>{{ message }}</p>
    <button type="button" class="alert-close" aria-label="Close" @click="$emit('dismiss')">
      &times;
    </button>
  </div>
</template>
