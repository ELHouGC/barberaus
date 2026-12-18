<template>
<OnboardingLayout>
  <RouterView v-slot="{ Component }">
    <component
      :is="Component"
      v-if="Component"
      v-on="stepListeners"
    />
  </RouterView>
</OnboardingLayout>
</template>

<script setup lang="ts">
import { RouterView, useRoute, useRouter } from 'vue-router'
import { useOnboardingStore } from '@/stores/onboarding.store'
import { useClientProfileStore } from '@/stores/client-profile.store'
import type { CropCoordinates } from '@/transport/profile.contracts'
import OnboardingLayout from '@/components/layout/onboarding/OnboardingLayout.vue'
import { computed } from 'vue'

const onboardingStore = useOnboardingStore()
const clientProfileStore = useClientProfileStore()
const route = useRoute()
const router = useRouter()

const stepListeners = computed(() => {
  const currentRouteName = route.name?.toString()

  if (currentRouteName === 'onboarding-avatar') {
    return {
      next: handleNext,
      skip: handleSkip,
      'avatar-saved': handleAvatarSaved,
    }
  }

  if (
    currentRouteName === 'onboarding-style-dna' ||
    currentRouteName === 'onboarding-location'
  ) {
    return {
      next: handleNext,
    }
  }

  return {}
})

interface AvatarSavedPayload {
  assetId: string | null
  assetUrl: string | null
  cropCoordinates: CropCoordinates | null
}

function handleAvatarSaved(payload: AvatarSavedPayload): void {
  onboardingStore.setAvatarSaved(
    payload.assetId,
    payload.assetUrl,
    payload.cropCoordinates,
  )
}

const nextRouteByStep: Record<string, string> = {
  'onboarding-avatar': 'onboarding-style-dna',
  'onboarding-style-dna': 'onboarding-location',
}

const skipRouteByStep: Record<string, string> = {
  'onboarding-avatar': 'onboarding-style-dna',
}

async function handleNext(): Promise<void> {
  const currentRouteName = route.name?.toString()

  if (currentRouteName === 'onboarding-location') {
    // The app session may have loaded the client profile before onboarding
    // saved its avatar. Re-read the projection before mounting the client feed.
    await clientProfileStore.restoreForCurrentSession(true)
    await router.replace({ name: 'clientfeed' })
    return
  }

  const destination = currentRouteName
    ? nextRouteByStep[currentRouteName]
    : undefined

  if (!destination || !router.hasRoute(destination)) {
    console.warn(
      `[onboarding] Next route is not registered for "${currentRouteName ?? 'unnamed route'}".`,
    )
    return
  }

  await router.push({ name: destination })
}

async function handleSkip(): Promise<void> {
  const currentRouteName = route.name?.toString()

  // The avatar step discards local unsaved edits before emitting skip.
  // Do not clear the persisted profile value here.
  const destination = currentRouteName
    ? skipRouteByStep[currentRouteName]
    : undefined

  if (!destination || !router.hasRoute(destination)) {
    console.warn(
      `[onboarding] Skip route is not registered for "${currentRouteName ?? 'unnamed route'}".`,
    )
    return
  }

  await router.push({ name: destination })
}
</script>
