<script setup lang="ts">
import { RouterLink } from 'vue-router'

import InlineEdit from '@/components/Common/InlineEdit.vue'
import type { RecordPatchInput } from '@/api/records'
import type { RecordMinified } from '@/gen/record'
import { useRecordsStore } from '@/stores/records'
import { fromDateInputValue, toDateInputValue } from '@/utils/datetime'

const props = defineProps<{ record: RecordMinified }>()
const store = useRecordsStore()

/** PATCH one field, always against the version this row was rendered with. */
async function save(patch: Partial<RecordPatchInput>): Promise<void> {
  const updated = await store.patch(props.record.id, {
    ...patch,
    version: props.record.version,
  })
  if (!updated) throw new Error(store.error ?? 'Could not save the record')
}
</script>

<template>
  <tr>
    <td>
      <InlineEdit
        label="title"
        :value="record.name"
        :save="(value) => save({ name: value })"
        :edit-on-click="false"
        hover
      >
        <template #display>
          <RouterLink :to="`/${record.id}`">{{ record.name }}</RouterLink>
        </template>
      </InlineEdit>
    </td>
    <td>
      <InlineEdit
        label="watched date"
        type="date"
        :value="toDateInputValue(record.date)"
        :save="(value) => save({ date: fromDateInputValue(value) })"
        :edit-on-click="false"
        hover
      />
    </td>
    <td>
      <InlineEdit
        label="rating"
        type="rating"
        :value="String(record.rating)"
        :save="(value) => save({ rating: Number(value) })"
        :edit-on-click="false"
        hover
      />
    </td>
  </tr>
</template>
