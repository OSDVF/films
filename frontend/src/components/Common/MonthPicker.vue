<script setup lang="ts">
import { ref, watch } from 'vue'
import { onClickOutside } from '@vueuse/core'

import { formatMonth, isValidMonth } from '@/utils/datetime'

/**
 * Month picker as a dropdown (Mucss `details.dropdown`).
 *
 * Explicit month/year controls instead of `<input type="month">`, whose native
 * picker only exists in Chromium-based browsers.
 */
const props = defineProps<{ month: string }>()
const emit = defineEmits<{ select: [month: string] }>()

const menu = ref<HTMLDetailsElement | null>(null)
const selectedMonth = ref(Number(props.month.slice(5, 7)) || 1)
const selectedYear = ref<number | ''>(
  Number(props.month.slice(0, 4)) || new Date().getUTCFullYear(),
)

const monthNames = Array.from({ length: 12 }, (_, index) =>
  new Intl.DateTimeFormat(undefined, { month: 'long', timeZone: 'UTC' }).format(
    new Date(Date.UTC(2000, index, 1)),
  ),
)

// Follow the parent when the route changes (arrows, URL, ...).
watch(
  () => props.month,
  (value) => {
    const year = Number(value.slice(0, 4))
    const monthOfYear = Number(value.slice(5, 7))
    if (year) selectedYear.value = year
    if (monthOfYear) selectedMonth.value = monthOfYear
    close()
  },
)

onClickOutside(menu, close)

function close(): void {
  if (menu.value) menu.value.open = false
}

function submit(): void {
  close()
  const year = Number(selectedYear.value)
  const value = `${year}-${String(selectedMonth.value).padStart(2, '0')}`
  if (year >= 1 && year <= 9999 && isValidMonth(value)) {
    emit('select', value)
  }
}
</script>

<template>
  <details ref="menu" class="dropdown">
    <summary>{{ formatMonth(month) }}</summary>
    <ul>
      <li>
        <form @submit.prevent="submit">
          <fieldset role="group">
            <select v-model.number="selectedMonth" aria-label="Month" style="min-width: 9em">
              <option v-for="(name, index) in monthNames" :key="index" :value="index + 1">
                {{ name }}
              </option>
            </select>
            <input
              v-model.number="selectedYear"
              type="number"
              min="1"
              max="9999"
              aria-label="Year"
              style="min-width: 5em"
            />
            <button class="btn btn-primary" type="submit">Go</button>
          </fieldset>
        </form>
      </li>
    </ul>
  </details>
</template>
