<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue'

import RatingStars from '@/components/Common/RatingStars.vue'
import { formatDate, fromDateInputValue } from '@/utils/datetime'
import { MAX_RATING, RATING_VALUES, USE_STAR_SELECT } from '@/utils/rating'

/**
 * A value that turns into an input in place.
 *
 * `value` is always the raw editable form (`YYYY-MM-DD` for dates, the rating
 * as a string from 0 to `MAX_RATING`); display formatting happens here. `save`
 * performs the actual update and rejects on failure, in which case the editor
 * stays open with the error shown.
 */
const props = withDefaults(
  defineProps<{
    label: string
    value: string
    save: (value: string) => Promise<void>
    type?: 'text' | 'date' | 'rating' | 'textarea'
    /** Open the editor when the value itself is clicked. */
    editOnClick?: boolean
    /** Show an edit button on hover/focus instead. */
    hover?: boolean
    /** What to show for an empty value. */
    emptyText?: string
  }>(),
  { type: 'text', editOnClick: true, hover: false, emptyText: '–' },
)

const editing = ref(false)
const saving = ref(false)
const error = ref<string | null>(null)
const draft = ref(props.value)
const input = ref<HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement | null>(null)

const display = computed(() =>
  props.type === 'date' ? formatDate(fromDateInputValue(props.value)) : props.value,
)

watch(
  () => props.value,
  (value) => {
    if (!editing.value) draft.value = value
  },
)

async function startEditing(): Promise<void> {
  draft.value = props.value
  error.value = null
  editing.value = true
  await nextTick()
  input.value?.focus()
}

function cancel(): void {
  editing.value = false
  error.value = null
}

async function submit(): Promise<void> {
  if (saving.value) return
  if (draft.value === props.value) {
    cancel()
    return
  }

  saving.value = true
  error.value = null
  try {
    await props.save(draft.value)
    editing.value = false
  } catch (err) {
    error.value = err instanceof Error ? err.message : 'Could not save'
  } finally {
    saving.value = false
  }
}
</script>

<template>
  <span class="inline-edit">
    <template v-if="!editing">
      <button v-if="editOnClick" type="button" class="inline-edit__trigger" @click="startEditing">
        <slot name="display">
          <RatingStars v-if="type === 'rating'" :rating="Number(value)" />
          <span
            v-else
            class="inline-edit__text"
            :class="{ 'inline-edit__text--multiline': type === 'textarea' }"
          >
            {{ display || emptyText }}
          </span>
        </slot>
      </button>
      <span v-else class="inline-edit__value">
        <slot name="display">
          <RatingStars v-if="type === 'rating'" :rating="Number(value)" />
          <span
            v-else
            class="inline-edit__text"
            :class="{ 'inline-edit__text--multiline': type === 'textarea' }"
          >
            {{ display || emptyText }}
          </span>
        </slot>
      </span>

      <button
        v-if="hover"
        type="button"
        class="inline-edit__pencil"
        :aria-label="`Edit ${label}`"
        @click="startEditing"
      >
        <i-mdi-pencil style="font-size: 0.8rem; margin-top: -0.2rem" />
      </button>
    </template>

    <span
      v-else
      class="inline-edit__editor"
      :style="{ width: type === 'textarea' ? '100%' : 'auto' }"
    >
      <select
        v-if="type === 'rating' && USE_STAR_SELECT"
        ref="input"
        v-model="draft"
        :aria-label="label"
        @keydown.esc="cancel"
        @keydown.enter.prevent="submit"
      >
        <option v-for="value in RATING_VALUES" :key="value" :value="String(value)">
          {{ value }} ★
        </option>
      </select>
      <input
        v-else-if="type === 'rating'"
        ref="input"
        :value="draft"
        type="number"
        min="0"
        :max="MAX_RATING"
        :aria-label="label"
        @input="draft = ($event.target as HTMLInputElement).value"
        @keydown.esc="cancel"
        @keydown.enter.prevent="submit"
      />
      <textarea
        v-else-if="type === 'textarea'"
        ref="input"
        v-model="draft"
        :aria-label="label"
        rows="3"
        @keydown.esc="cancel"
        style="width: 100%"
      />
      <input
        v-else
        ref="input"
        v-model="draft"
        :type="type === 'date' ? 'date' : 'text'"
        :aria-label="label"
        @keydown.esc="cancel"
        @keydown.enter.prevent="submit"
      />

      <span class="inline-edit__actions">
        <button
          type="button"
          class="btn btn-primary"
          :disabled="saving"
          :aria-busy="saving"
          @click="submit"
        >
          Save
        </button>
        <button type="button" class="btn btn-secondary btn-outline" @click="cancel">Cancel</button>
      </span>

      <small v-if="error" class="inline-edit__error">{{ error }}</small>
    </span>
  </span>
</template>

<style>
.inline-edit {
  display: inline-flex;
  align-items: center;
  gap: 0.25rem;
}

.inline-edit__trigger {
  all: unset;
  cursor: text;
}
.inline-edit__trigger:hover {
  text-decoration: underline dotted;
}
.inline-edit__trigger:focus-visible {
  outline: 2px solid var(--mu-primary, currentColor);
  outline-offset: 2px;
}

.inline-edit__text--multiline {
  white-space: pre-line;
}

/* The pencil only appears for the field it belongs to. */
.inline-edit__pencil {
  width: auto;
  margin: 0;
  padding: 0.1rem 0.35rem;
  opacity: 0;
  transition: opacity 120ms;
}
.inline-edit:hover .inline-edit__pencil,
.inline-edit:focus-within .inline-edit__pencil {
  opacity: 1;
}

.inline-edit__editor {
  display: inline-flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 0.25rem;
}
.inline-edit__editor input,
.inline-edit__editor select,
.inline-edit__editor textarea {
  width: auto;
  min-width: 10rem;
  margin: 0;
}
.inline-edit__actions {
  display: inline-flex;
  gap: 0.25rem;
}
.inline-edit__actions button {
  width: auto;
  margin: 0;
}
.inline-edit__error {
  color: var(--mu-error, crimson);
}
</style>
