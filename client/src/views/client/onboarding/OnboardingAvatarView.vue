<template>
  <!-- Keep this parent route mounted while its nested camera route is active. -->
  <template v-if="!isCameraRoute">
    <OnboardingStepHeader
      :step-label="translate('onboarding.steps.avatar')"
      show-skip
      @skip="handleSkip"
    />

    <div class="flex flex-1 flex-col items-center justify-center px-4 py-8 text-center">
      <div class="mx-auto mb-8 max-w-xs">
        <h1 class="text-2xl font-bold tracking-tight text-tx-primary">
          {{ displayPreviewUrl ? translate('onboarding.avatar.titleWithPhoto') : translate('onboarding.avatar.titleWithoutPhoto') }}
        </h1>

        <p class="mt-2 text-sm leading-6 text-tx-secondary">
          {{
            displayPreviewUrl
              ? translate('onboarding.avatar.descriptionWithPhoto')
              : translate('onboarding.avatar.descriptionWithoutPhoto')
          }}
        </p>
      </div>

      <AvatarPicker
        :imageUrl="displayPreviewUrl"
        @click="handleAvatarClick"
      />

      <p class="mt-6 text-xs text-tx-muted">
        {{
          displayPreviewUrl
            ? translate('onboarding.avatar.tapToAdjust')
            : translate('onboarding.avatar.chooseSource')
        }}
      </p>

      <div
        v-if="!displayPreviewUrl && !pendingRemoval"
        class="mt-8 w-full max-w-xs space-y-3"
      >
        <button
          class="flex h-12 w-full items-center justify-center gap-2 rounded-xl bg-brand text-sm font-bold text-app-bg transition hover:bg-brand-hover"
          type="button"
          :disabled="isLoading"
          @click="triggerGallery"
        >
          {{ translate('onboarding.avatar.uploadFromGallery') }}
        </button>

        <button
          class="flex h-12 w-full items-center justify-center gap-2 rounded-xl border border-border-subtle bg-app-surface text-sm font-semibold text-tx-primary transition hover:border-tx-muted disabled:cursor-not-allowed disabled:opacity-60"
          type="button"
          :disabled="cameraLaunchPending || isLoading"
          @click="selectCamera"
        >
          {{ cameraLaunchPending ? translate('onboarding.avatar.openingCamera') : translate('onboarding.avatar.takePicture') }}
        </button>
      </div>

      <div class="mt-4 w-full px-4 space-y-2">
        <div
          v-if="cameraLaunchPending"
          class="text-xs font-medium text-tx-secondary"
          role="status"
          aria-live="polite"
        >
          {{ translate('onboarding.avatar.checkingCameraPermission') }}
        </div>
        <div
          v-if="cameraErrorMessage"
          class="rounded-lg border border-error-border bg-error-bg px-3 py-3 text-[13px] text-error-text"
          role="alert"
        >
          {{ cameraErrorMessage }}
        </div>
        <div
          v-if="visibleErrorKey"
          class="rounded-lg border border-error-border bg-error-bg px-3 py-3 text-[13px] text-error-text"
          role="alert"
        >
          {{ translate(visibleErrorKey) }}
        </div>
        <button
          v-if="alertKey && !isLoading"
          type="button"
          class="mx-auto rounded-lg border border-border-subtle px-4 py-2 text-sm font-semibold text-tx-primary disabled:opacity-60"
          @click="handleRetry"
        >
          {{ translate('onboarding.avatar.retry') }}
        </button>
      </div>

      <div
        v-if="isLoading"
        class="mt-4 animate-pulse text-xs font-semibold text-brand"
        role="status"
        aria-live="polite"
      >
        {{ stage === 'removing' ? translate('onboarding.avatar.checkingRemove') : translate('onboarding.avatar.savingPhoto') }}
      </div>
    </div>

    <template v-if="displayPreviewUrl || pendingRemoval">
      <BottomAction
        :disabled="isLoading"
        @click="handleContinue"
      >
        {{
          isLoading
            ? translate('onboarding.avatar.processing')
            : pendingRemoval
              ? translate('onboarding.avatar.removeContinue')
              : translate('onboarding.avatar.continueStyles')
        }}
      </BottomAction>
    </template>

    <AvatarSourceSheet
      v-if="sourceSheetOpen"
      @close="sourceSheetOpen = false"
      @select-gallery="selectGallery"
      @select-camera="selectCamera"
    />

    <AvatarCropper
      v-if="cropSource"
      :imageSrc="cropSource"
      :hasExistingAvatar="!!displayPreviewUrl"
      @cancel="cancelCropper"
      @remove="handleRemoveAvatar"
      @reselect="handleReselectAvatar"
      @save="onCropSavedLocally"
    />
  </template>

  <RouterView v-else v-slot="{ Component }">
    <component
      :is="Component"
      v-if="Component"
      @captured="handleCameraCaptured"
      @close="handleCameraClose"
    />
  </RouterView>
</template>

<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { RouterView, useRoute, useRouter } from 'vue-router'
import { checkPermissions, requestPermissions } from 'tauri-plugin-camera-kessdev'
import OnboardingStepHeader from '@/components/onboarding/OnboardingStepHeader.vue'
import type { CropCoordinates } from '@/transport/profile.contracts'
import BottomAction from '@/components/onboarding/BottomAction.vue'
import AvatarPicker from '@/components/onboarding/avatar/AvatarPicker.vue'
import AvatarSourceSheet from '@/components/onboarding/avatar/AvatarSourceSheet.vue'
import AvatarCropper from '@/components/onboarding/avatar/AvatarCropper.vue'
import { useAvatarHandling } from '@/composables/useAvatarHandling'
import { useAvatarGallery } from '@/composables/useAvatarGallery'
import { computed, ref } from 'vue'

const emit = defineEmits<{
  (e: 'next'): void
  (e: 'skip'): void
  (e: 'avatar-saved', payload: {
    assetId: string | null
    assetUrl: string | null
    cropCoordinates: CropCoordinates | null
  }): void
}>()

const { t: translate } = useI18n()
const route = useRoute()
const router = useRouter()

const isCameraRoute = computed(() => route.name === 'onboarding-avatar-camera')
const cameraLaunchPending = ref(false)
const cameraErrorMessage = ref<string | null>(null)

const {
  persistedAssetId,
  persistedAssetUrl,
  displayPreviewUrl,
  sourceSheetOpen,
  cropSource,
  validationErrorKey,
  avatarDebugMessage,
  pendingRawFile,
  pendingCropData,
  pendingCropUpdate,
  pendingRemoval,
  stage,
  isLoading,
  visibleErrorKey,
  uploadedUrl,
  uploadedAssetId,
  openCropperForFile,
  handleAvatarClick,
  cancelCropper,
  handleReselectAvatar,
  onCropSavedLocally,
  handleRemoveAvatar,
  resetState,
  markAvatarSaved,
  markAvatarRemoved,
  executeUpload,
  saveExistingAvatar,
  removeAvatar,
  retry,
  alertKey,
} = useAvatarHandling()

const { triggerGallery } = useAvatarGallery(
  openCropperForFile,
  (key) => { validationErrorKey.value = key },
  (msg) => { avatarDebugMessage.value = msg },
  () => isLoading.value,
)

function selectGallery() {
  sourceSheetOpen.value = false
  cameraErrorMessage.value = null
  void triggerGallery()
}

async function selectCamera() {
  if (cameraLaunchPending.value || isLoading.value) return

  sourceSheetOpen.value = false
  cameraErrorMessage.value = null
  cameraLaunchPending.value = true

  try {
    let permission = await checkPermissions()

    if (permission !== 'granted') {
      await requestPermissions()
      permission = await checkPermissions()
    }

    if (permission !== 'granted') {
      cameraErrorMessage.value =
        translate('onboarding.avatar.cameraPermissionDenied')
      return
    }

    await router.push({ name: 'onboarding-avatar-camera' })
  } catch (error) {
    console.error('[avatar] Failed to authorize or open camera route:', error)
    cameraErrorMessage.value =
      translate('onboarding.avatar.cameraOpenFailed')
  } finally {
    cameraLaunchPending.value = false
  }
}

async function handleCameraCaptured(file: File) {
  try {
    await openCropperForFile(file)
  } catch (error) {
    console.error('[avatar] Failed to open captured photo in cropper:', error)
    cameraErrorMessage.value =
      translate('onboarding.avatar.capturedPhotoOpenFailed')
  } finally {
    await returnToAvatarRoute()
  }
}

function handleCameraClose() {
  void returnToAvatarRoute()
}

async function returnToAvatarRoute() {
  try {
    await router.replace({ name: 'onboarding-avatar' })
  } catch (error) {
    console.error('[avatar] Failed to return from camera route:', error)
  }
}

function finishWithAvatar(
  assetId: string | null,
  assetUrl: string | null,
  crop: CropCoordinates | null,
) {
  emit('avatar-saved', {
    assetId,
    assetUrl,
    cropCoordinates: crop ? { ...crop } : null,
  })

  if (assetId && assetUrl && crop) {
    markAvatarSaved(assetId, assetUrl, crop)
  } else {
    markAvatarRemoved()
  }

  emit('next')
}

async function handleContinue() {
  if (isLoading.value || cameraLaunchPending.value) return
  validationErrorKey.value = null

  if (pendingRemoval.value) {
    await removeAvatar()
    if (alertKey.value || stage.value !== 'done') return
    finishWithAvatar(null, null, null)
    return
  }

  if (pendingRawFile.value && pendingCropData.value) {
    const crop = { ...pendingCropData.value }
    await executeUpload(pendingRawFile.value, crop)
    if (
      alertKey.value ||
      stage.value !== 'done' ||
      !uploadedUrl.value ||
      !uploadedAssetId.value
    ) return
    finishWithAvatar(uploadedAssetId.value, uploadedUrl.value, crop)
    return
  }

  if (
    pendingCropUpdate.value &&
    persistedAssetId.value &&
    persistedAssetUrl.value &&
    pendingCropData.value
  ) {
    const crop = { ...pendingCropData.value }
    await saveExistingAvatar(persistedAssetId.value, persistedAssetUrl.value, crop)
    if (alertKey.value || stage.value !== 'done') return
    finishWithAvatar(persistedAssetId.value, persistedAssetUrl.value, crop)
    return
  }

  // No avatar change is pending. The existing saved image is already durable.
  emit('next')
}

async function handleRetry() {
  if (isLoading.value || !alertKey.value) return

  await retry()
  if (alertKey.value || stage.value !== 'done') return

  if (pendingRemoval.value) {
    finishWithAvatar(null, null, null)
    return
  }

  if (
    uploadedUrl.value &&
    uploadedAssetId.value &&
    pendingRawFile.value &&
    pendingCropData.value
  ) {
    finishWithAvatar(uploadedAssetId.value, uploadedUrl.value, pendingCropData.value)
    return
  }

  if (
    pendingCropUpdate.value &&
    persistedAssetId.value &&
    persistedAssetUrl.value &&
    pendingCropData.value
  ) {
    finishWithAvatar(persistedAssetId.value, persistedAssetUrl.value, pendingCropData.value)
  }
}

function handleSkip() {
  if (isLoading.value || cameraLaunchPending.value) return
  resetState()
  emit('skip')
}
</script>
