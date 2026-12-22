import '@digicreon/mucss/dist/mu.css'

import { createApp } from 'vue'
import { createPinia } from 'pinia'

import App from './App.vue'
import router from './router'
import { onUnauthorized } from '@/api/client'
import { useAuthStore } from '@/stores/auth'

const app = createApp(App)
const pinia = createPinia()

app.use(pinia)
app.use(router)

// Any 401 means the session cookie is gone or expired: go back to login,
// remembering where the user wanted to go.
const auth = useAuthStore(pinia)
onUnauthorized(() => {
  auth.markUnauthenticated()
  const current = router.currentRoute.value
  if (current.path !== '/login') {
    void router.push({ path: '/login', query: { redirect: current.fullPath } })
  }
})

app.mount('#app')
