<script setup lang="ts">
// `/list` is not a real page: always show the first page of records.
definePage({ redirect: '/list/1' })
</script>

<template>
  <p>Redirecting…</p>
</template>
