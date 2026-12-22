<script setup lang="ts">
import { reactive } from 'vue'

import type { RecordPatchInput } from '@/api/records'
import type { Record as FilmRecord } from '@/gen/record'
import { fromDateInputValue, toDateInputValue } from '@/utils/datetime'

const props = defineProps<{ record: FilmRecord; submitting?: boolean }>()
const emit = defineEmits<{ submit: [patch: RecordPatchInput]; cancel: [] }>()

const form = reactive({
  name: props.record.name,
  date: toDateInputValue(props.record.date),
  rating: props.record.rating,
  description: props.record.description,
})

const ratings = [5, 4, 3, 2, 1, 0]

function submit(): void {
  emit('submit', {
    name: form.name.trim(),
    date: fromDateInputValue(form.date),
    rating: form.rating,
    description: form.description,
    version: props.record.version,
  })
}
</script>

<template>
  <form @submit.prevent="submit">
    <label>
      Title
      <input v-model="form.name" name="name" required maxlength="200" placeholder="Film title" />
    </label>

    <div class="row">
      <label class="col-12 col-md-6">
        Watched on
        <input v-model="form.date" name="date" type="date" required />
      </label>
      <label class="col-12 col-md-6">
        Rating
        <select v-model.number="form.rating" name="rating">
          <option v-for="value in ratings" :key="value" :value="value">
            {{ value }} {{ '★'.repeat(value) || '–' }}
          </option>
        </select>
      </label>
    </div>

    <label>
      Notes
      <textarea v-model="form.description" name="description" rows="6" maxlength="10000" />
    </label>

    <div class="row">
      <div class="col-6">
        <button type="submit" :aria-busy="submitting" :disabled="submitting">Save</button>
      </div>
      <div class="col-6">
        <button type="button" class="secondary outline" @click="emit('cancel')">Cancel</button>
      </div>
    </div>
  </form>
</template>
