<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'

import ErrorAlert from '@/components/Common/ErrorAlert.vue'
import InlineEdit from '@/components/Common/InlineEdit.vue'
import type { RecordPatchInput } from '@/api/records'
import type { Record as WatchRecord } from '@/gen/record'
import { useRecordsStore } from '@/stores/records'
import { fromDateInputValue, toDateInputValue } from '@/utils/datetime'

const route = useRoute()
const router = useRouter()
const store = useRecordsStore()

const id = computed(() => Number.parseInt(String(route.params.record ?? ''), 10))
const record = ref<WatchRecord | null>(null)
const loading = ref(true)
const deleteDialog = ref<HTMLDialogElement | null>(null)

onMounted(async () => {
  if (Number.isInteger(id.value) && id.value > 0) {
    record.value = await store.fetchOne(id.value)
  }
  loading.value = false
})

/** PATCH one field and keep the local record (and its version) fresh. */
async function save(patch: Partial<RecordPatchInput>): Promise<void> {
  if (!record.value) return
  const updated = await store.patch(record.value.id, {
    ...patch,
    version: record.value.version,
  })
  if (!updated) throw new Error(store.error ?? 'Could not save the record')
  record.value = updated
}

function askDelete(): void {
  store.clearError()
  deleteDialog.value?.showModal()
}

async function remove(): Promise<void> {
  if (!record.value) return
  if (await store.remove(record.value.id)) {
    deleteDialog.value?.close()
    await router.push('/list/1')
  }
}
</script>

<template>
  <p v-if="loading"><span class="spinner"></span> Loading…</p>

  <article v-else-if="record">
    <header>
      <h1>
        <InlineEdit label="title" :value="record.name" :save="(value) => save({ name: value })" />
      </h1>
      <p>
        <InlineEdit
          label="watched date"
          type="date"
          :value="toDateInputValue(record.date)"
          :save="(value) => save({ date: fromDateInputValue(value) })"
        />
        ·
        <InlineEdit
          label="rating"
          type="rating"
          :value="String(record.rating)"
          :save="(value) => save({ rating: Number(value) })"
        />
      </p>
    </header>

    <InlineEdit
      label="notes"
      type="textarea"
      style="width: 100%"
      empty-text="No notes."
      :value="record.description"
      :save="(value) => save({ description: value })"
    />

    <footer role="group">
      <RouterLink :to="`/${record.id}/edit`" role="button" class="btn btn-primary">
        <i-mdi-pencil /> Edit
      </RouterLink>
      <button class="btn btn-secondary" @click="askDelete"><i-mdi-trash /> Delete</button>
      <RouterLink to="/list/1" class="btn"><i-mdi-arrow-left /> Back to records</RouterLink>
    </footer>

    <dialog ref="deleteDialog" class="modal-sm">
      <article>
        <button class="modal-close" aria-label="Close" @click="deleteDialog?.close()">
          &times;
        </button>
        <h3>Delete record</h3>
        <p>Delete “{{ record.name }}”? This cannot be undone.</p>

        <ErrorAlert v-if="store.error" :message="store.error" @dismiss="store.clearError()" />

        <footer>
          <button class="btn btn-outline btn-secondary" @click="deleteDialog?.close()">
            Cancel
          </button>
          <button class="btn btn-primary" @click="remove">Delete</button>
        </footer>
      </article>
    </dialog>
  </article>

  <div v-else class="alert alert-error"><p>Record not found.</p></div>
</template>
