<script setup lang="ts">
import { onMounted, reactive, ref } from 'vue'

import type { RecordUpdateInput } from '@/api/records'
import type { Record as WatchRecord } from '@/gen/record'
import { fromDateInputValue, toDateInputValue } from '@/utils/datetime'
import { MAX_RATING, RATING_VALUES, USE_STAR_SELECT } from '@/utils/rating'

const props = withDefaults(
  defineProps<{
    record: WatchRecord
    submitting?: boolean
    submitLabel?: string
    /** Field focused on first render. */
    autofocus?: 'name' | 'date'
  }>(),
  { submitting: false, submitLabel: 'Save', autofocus: 'name' },
)
const emit = defineEmits<{ submit: [input: RecordUpdateInput]; cancel: [] }>()

const form = reactive({
  name: props.record.name,
  date: toDateInputValue(props.record.date),
  rating: props.record.rating as number | '',
  description: props.record.description,
})


const nameInput = ref<HTMLInputElement | null>(null)
const dateInput = ref<HTMLInputElement | null>(null)

onMounted(() => {
  const target = props.autofocus === 'date' ? dateInput.value : nameInput.value
  target?.focus()
})

function submit(): void {
  const date = fromDateInputValue(form.date)
  if (!date) return

  emit('submit', {
    name: form.name.trim(),
    date,
    rating: Number(form.rating),
    description: form.description,
    version: props.record.version,
  })
}
</script>

<template>
  <form @submit.prevent="submit">
    <label>
      Title
      <input
        ref="nameInput"
        v-model="form.name"
        name="name"
        required
        maxlength="200"
        placeholder="Film title"
      />
    </label>

    <div class="row">
      <label class="col-12 col-md-6">
        Watched on
        <input ref="dateInput" v-model="form.date" name="date" type="date" required />
      </label>
      <label class="col-12 col-md-6">
        Rating
        <select v-if="USE_STAR_SELECT" v-model.number="form.rating" name="rating">
          <option v-for="value in RATING_VALUES" :key="value" :value="value">
            {{ value }} {{ '★'.repeat(value) || '–' }}
          </option>
        </select>
        <input
          v-else
          v-model.number="form.rating"
          name="rating"
          type="number"
          min="0"
          :max="MAX_RATING"
        />
      </label>
    </div>

    <label>
      Notes
      <textarea v-model="form.description" name="description" rows="6" maxlength="10000" />
    </label>

    <div role="group">
      <button class="btn btn-primary" type="submit" :aria-busy="submitting" :disabled="submitting">
        {{ submitLabel }}
      </button>
      <button type="button" class="btn btn-secondary btn-outline" @click="emit('cancel')">
        Cancel
      </button>
    </div>
  </form>
</template>
