<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { onClickOutside } from '@vueuse/core'

import RecordList from '@/components/List/RecordList.vue'
import { useRecordPage } from '@/composables/useRecordPage'

const route = useRoute()
const router = useRouter()

const page = computed(() => {
  const value = Number.parseInt(String(route.params.page ?? '1'), 10)
  return Number.isFinite(value) && value > 0 ? value : 1
})

const { records, total, totalPages, loading, error, clearError } = useRecordPage({ page })

// The page picker lives in a popup between the prev/next arrows.
const pageMenu = ref<HTMLDetailsElement | null>(null)
const pageInput = ref<number | ''>(page.value)

// Follow the route when the user navigates with the arrows or the picker.
watch(page, (value) => {
  pageInput.value = value
  if (pageMenu.value) pageMenu.value.open = false
})

onClickOutside(pageMenu, () => {
  if (pageMenu.value) pageMenu.value.open = false
})

function openPage(): void {
  if (pageMenu.value) pageMenu.value.open = false
  const target = Math.min(Math.max(1, Math.trunc(Number(pageInput.value)) || 1), totalPages.value)
  void router.push(`/list/${target}`)
}
</script>

<template>
  <hgroup>
    <h1>Records</h1>
    <p>{{ total }} films recorded</p>
  </hgroup>

  <RecordList
    :records="records"
    :loading="loading"
    :error="error"
    create-href="/create"
    @dismiss-error="clearError"
  />

  <nav aria-label="Pagination">
    <ul class="pagination">
      <li class="pagination-prev" :class="{ disabled: page <= 1 }">
        <RouterLink v-if="page > 1" :to="`/list/${page - 1}`">« Prev</RouterLink>
        <span v-else>« Prev</span>
      </li>
      <li>
        <details ref="pageMenu" class="dropdown">
          <summary>{{ page }} / {{ totalPages }}</summary>
          <ul>
            <li>
              <form @submit.prevent="openPage">
                <fieldset role="group">
                  <input
                    v-model.number="pageInput"
                    type="number"
                    min="1"
                    :max="totalPages"
                    aria-label="Jump to page"
                    style="min-width: 4em"
                  />
                  <button class="btn btn-primary" type="submit">Go</button>
                </fieldset>
              </form>
            </li>
          </ul>
        </details>
      </li>
      <li class="pagination-next" :class="{ disabled: page >= totalPages }">
        <RouterLink v-if="page < totalPages" :to="`/list/${page + 1}`">Next »</RouterLink>
        <span v-else>Next »</span>
      </li>
    </ul>
  </nav>
</template>
