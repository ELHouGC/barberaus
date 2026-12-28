<template>
  <div class="mt-4 rounded-xl border border-warning-border bg-warning-bg p-3">
    <p class="text-xs leading-5 text-warning-text">
      {{ type === 'camera' 
        ? t('onboarding.permission.cameraDenied') 
        : t('onboarding.permission.galleryNeeded') }}
    </p>
    <button
      class="mt-2 text-xs font-bold text-tx-primary underline underline-offset-4"
      @click="openSettings"
      type="button"
    >
      {{ t('onboarding.permission.openSettings') }}
    </button>
  </div>
</template>

<script setup lang="ts">
import { useI18n } from 'vue-i18n'

const { t } = useI18n()

defineProps<{ type: 'gallery' | 'camera' }>()

function openSettings() {
  window.open('about:preferences#privacy', '_blank', 'noopener,noreferrer')
}
</script>