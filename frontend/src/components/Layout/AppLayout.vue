<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'

import { useAuthStore } from '@/stores/auth'
import { currentMonth } from '@/utils/datetime'

const route = useRoute()
const router = useRouter()
const auth = useAuthStore()

const thisMonth = currentMonth()
// The login page is the only one without navigation.
const showNavigation = computed(() => route.path !== '/login')

// State of the CSS-driven hamburger menu, so it can be closed on navigation.
const menuOpen = ref(false)
watch(
  () => route.fullPath,
  () => {
    menuOpen.value = false
  },
)

async function logout(): Promise<void> {
  await auth.logout()
  await router.push('/login')
}
</script>

<template>
  <header v-if="showNavigation">
    <nav class="container">
      <ul>
        <li>
          <RouterLink to="/"
            ><strong><i-mdi-movie-star /> Films</strong></RouterLink
          >
        </li>
      </ul>

      <input id="app-nav" v-model="menuOpen" type="checkbox" class="navbar-toggle" hidden />
      <label for="app-nav" class="navbar-burger">☰</label>

      <!-- Any click in the menu (link or button) closes it. -->
      <ul class="navbar-menu" @click="menuOpen = false">
        <li>
          <RouterLink to="/"><i-mdi-view-dashboard /> Dashboard</RouterLink>
        </li>
        <li>
          <RouterLink to="/list/1"><i-mdi-movie-star /> Records</RouterLink>
        </li>
        <li>
          <RouterLink :to="`/month/${thisMonth}`"> <i-mdi-calendar /> This month </RouterLink>
        </li>
        <li>
          <RouterLink to="/statistics"><i-mdi-chart-bar /> Statistics</RouterLink>
        </li>
        <li>
          <button class="outline" @click="logout"><i-mdi-logout /> Log out</button>
        </li>
      </ul>
    </nav>
  </header>

  <main class="container">
    <slot />
  </main>
</template>
