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
if (sessionRestored) {
  await useClientProfileStore().restoreForCurrentSession()
}
app.use(router)
app.use(i18n)


app.mount('#app')