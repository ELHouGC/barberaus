import { useAuthStore } from '@/stores/auth'
import { createRouter, createWebHistory } from 'vue-router'

const router = createRouter({
  history: createWebHistory(),
  routes: [
    {
      path: '/login',
      name: 'login',
      component: () => import('@/views/auth/LoginScreen.vue'),
      meta: { requiresGuest: true }
    },
    {
      path: '/signup',
      name: 'signup',
      component: () => import('@/views/auth/SignupScreen.vue'),
      meta: { requiresGuest: true }
    },
    {
      path: '/verify',
      name: 'verify',
      component: () => import('@/views/auth/VerifyScreen.vue'),
      meta: { requiresGuest: true }
    },
    {
      path: '/profile-recovery',
      name: 'profile-recovery',
      component: () => import('@/views/auth/ProfileRecoveryView.vue'),
      meta: { requiresAuth: true }
    },
    {
      path: '/barber/onboarding',
      name: 'barber-onboarding',
      component: () => import('@/views/barber/BecomeBarberView.vue'),
      meta: { requiresAuth: true },
    },
    {
      path: '/barber/workspace',
      name: 'barber-workspace',
      component: () => import('@/views/barber/BarberWorkspaceView.vue'),
      meta: { requiresAuth: true },
    },
    {
      path: '/clientfeed',
      component: () => import('@/views/client/ClientAppShell.vue'),
      meta: { requiresAuth: true },
      children: [
        {
          path: '',
          name: 'clientfeed',
          component: () => import('@/views/client/ClientFeed.vue'),
        },
        {
          path: 'discover',
          name: 'client-discovery',
          component: () => import('@/views/client/onboarding/OnboardingDiscoverView.vue'),
          props: { mode: 'client' },
        },
        {
          path: 'profile',
          name: 'client-profile',
          component: () => import('@/views/client/ClientProfileOverview.vue'),
        },
      ],
    },
    {
      path: '/onboarding',
      name: 'onboarding',
      component: () => import('@/views/client/onboarding/OnboardingFlowView.vue'),
      redirect: { name: 'onboarding-avatar' },
      meta: { requiresAuth: true },
      children: [
        {
          path: 'avatar',
          name: 'onboarding-avatar',
          component: () => import('@/views/client/onboarding/OnboardingAvatarView.vue'),
          children: [
            {
              path: 'camera',
              name: 'onboarding-avatar-camera',
              component: () => import('@/views/client/onboarding/OnboardingAvatarCameraView.vue'),
            },
          ],
        },
        {
          path: 'style-dna',
          name: 'onboarding-style-dna',
          component: () => import('@/views/client/onboarding/OnboardingStyleDnaView.vue'),
        },
        {
          path: 'location',
          name: 'onboarding-location',
          component: () => import('@/views/client/onboarding/OnboardingDiscoverView.vue'),
        },
      ],
    },
    {
      path: '/',
      redirect: '/clientfeed'
    }
  ]
})

// Global navigation guard keeps the route tree aligned with the server-issued workspace.
router.beforeEach((to, _from, next) => {
  const authStore = useAuthStore()

  if (to.meta.requiresAuth && !authStore.isAuthenticated) {
    next({ name: 'login' })
    return
  }

  if (to.meta.requiresGuest && authStore.isAuthenticated) {
    next({ name: authStore.activeWorkspace === 'BARBER' ? 'barber-workspace' : 'clientfeed' })
    return
  }

  if (to.name === 'barber-workspace' && authStore.activeWorkspace !== 'BARBER') {
    next({ name: 'clientfeed' })
    return
  }

  if (
    authStore.activeWorkspace === 'BARBER' &&
    (to.path.startsWith('/clientfeed') || to.name === 'barber-onboarding')
  ) {
    next({ name: 'barber-workspace' })
    return
  }

  next()
})

export default router
