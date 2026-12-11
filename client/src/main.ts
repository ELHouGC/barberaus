import { createApp } from 'vue'
import { createPinia } from 'pinia'
import router from './router'
import './style.css'
import App from './App.vue'
import i18n from '@/i18n'
import { useAuthStore } from './stores/auth.ts'
import { useClientProfileStore } from './stores/client-profile.store'

const app = createApp(App)
const pinia = createPinia()

app.use(pinia)

const sessionRestored = await useAuthStore().refreshSession()
const profileStore = useClientProfileStore()

if (sessionRestored) {
  await profileStore.restoreForCurrentSession()
}

app.use(router)
await router.isReady()

// A profile may still be pending while the durable backend worker completes
// recovery. Do not route into onboarding or the feed until the profile exists.
if (sessionRestored && profileStore.status === 'not-initialized') {
  await router.replace({
    name: 'profile-recovery',
    query: { next: '/clientfeed' },
  })
}

app.use(i18n)
await router.isReady()
app.mount('#app')
