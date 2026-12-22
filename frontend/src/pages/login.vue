<script setup lang="ts">
import { ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'

import ErrorAlert from '@/components/Common/ErrorAlert.vue'
import { useAuthStore } from '@/stores/auth'

const auth = useAuthStore()
const router = useRouter()
const route = useRoute()

const login = ref('')
const password = ref('')

/** Only same-app paths may be used as a post-login redirect. */
function safeRedirect(value: unknown): string {
  return typeof value === 'string' && value.startsWith('/') && !value.startsWith('//') ? value : '/'
}

async function submit(): Promise<void> {
  if (await auth.login(login.value, password.value)) {
    await router.push(safeRedirect(route.query.redirect))
  }
}
</script>

<template>
  <article>
    <h1>Sign in</h1>
    <p>Log in with the admin account to manage your film records.</p>

    <form @submit.prevent="submit">
      <label>
        User Name
        <input v-model="login" name="login" autocomplete="username" required />
      </label>

      <label>
        Password
        <input
          v-model="password"
          name="password"
          type="password"
          autocomplete="current-password"
          required
        />
      </label>

      <ErrorAlert v-if="auth.error" :message="auth.error" @dismiss="auth.clearError()" />

      <button
        class="btn btn-primary"
        type="submit"
        :aria-busy="auth.loading"
        :disabled="auth.loading"
      >
        Log in
      </button>
    </form>
  </article>
</template>
