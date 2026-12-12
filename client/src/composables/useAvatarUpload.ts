import { ref, computed } from 'vue'
import { profileApi } from '@/transport/profile.api'
import { cloudinaryApi, CloudinaryUploadError } from '@/transport/cloudinary.api'
import type { CropCoordinates } from '@/transport/profile.contracts'

export type UploadStage =
  | 'idle'
  | 'signing'
  | 'uploading'
  | 'saving'
  | 'removing'
  | 'done'
  | 'error'

type RetryOperation =
  | { kind: 'upload'; file: Blob | File; crop: CropCoordinates }
  | { kind: 'save'; url: string; crop: CropCoordinates }
  | { kind: 'remove' }

export function useAvatarUpload() {
  const stage = ref<UploadStage>('idle')
  const alertKey = ref<string | null>(null)
  const uploadedUrl = ref<string | null>(null)

  // Retain the exact failed operation. A save failure after Cloudinary upload
  // retries only the API write; it must not upload a second asset.
  let retryOperation: RetryOperation | null = null
  let lastCloudinaryUrl: string | null = null

  const isLoading = computed(() =>
    ['signing', 'uploading', 'saving', 'removing'].includes(stage.value),
  )

  async function executeUpload(file: Blob | File, crop: CropCoordinates) {
    retryOperation = { kind: 'upload', file, crop }
    lastCloudinaryUrl = null
    uploadedUrl.value = null
    alertKey.value = null

    try {
      stage.value = 'signing'
      const sigResponse = await profileApi.getSignature()
      if (!sigResponse.success) {
        stage.value = 'error'
        alertKey.value = sigResponse.error.i18n_key
        return
      }

      stage.value = 'uploading'
      const cloudinaryResult = await cloudinaryApi.uploadOriginalImage(
        file,
        sigResponse.data,
      )
      lastCloudinaryUrl = cloudinaryResult.secure_url
      uploadedUrl.value = lastCloudinaryUrl

      retryOperation = {
        kind: 'save',
        url: lastCloudinaryUrl,
        crop,
      }
      await executeSave(lastCloudinaryUrl, crop)
    } catch (error: unknown) {
      stage.value = 'error'
      alertKey.value =
        error instanceof CloudinaryUploadError
          ? error.i18nKey
          : 'client.network'
    }
  }

  async function saveExistingAvatar(url: string, crop: CropCoordinates) {
    lastCloudinaryUrl = url
    uploadedUrl.value = url
    retryOperation = { kind: 'save', url, crop }
    alertKey.value = null
    await executeSave(url, crop)
  }

  async function executeSave(url: string, crop: CropCoordinates) {
    stage.value = 'saving'

    try {
      const response = await profileApi.saveAvatar({
        avatar_url: url,
        crop_coordinates: crop,
      })

      if (!response.success) {
        stage.value = 'error'
        alertKey.value = response.error.i18n_key
        retryOperation = { kind: 'save', url, crop }
        return
      }

      stage.value = 'done'
      alertKey.value = null
      retryOperation = null
    } catch {
      stage.value = 'error'
      alertKey.value = 'client.network'
      retryOperation = { kind: 'save', url, crop }
    }
  }

  async function removeAvatar() {
    retryOperation = { kind: 'remove' }
    alertKey.value = null
    await executeRemove()
  }

  async function executeRemove() {
    stage.value = 'removing'

    try {
      const response = await profileApi.removeAvatar()
      if (!response.success) {
        stage.value = 'error'
        alertKey.value = response.error.i18n_key
        retryOperation = { kind: 'remove' }
        return
      }

      stage.value = 'done'
      alertKey.value = null
      uploadedUrl.value = null
      lastCloudinaryUrl = null
      retryOperation = null
    } catch {
      stage.value = 'error'
      alertKey.value = 'client.network'
      retryOperation = { kind: 'remove' }
    }
  }

  async function retry() {
    const operation = retryOperation
    if (!operation) return

    alertKey.value = null

    switch (operation.kind) {
      case 'upload':
        // The upload may have succeeded before the response was lost.
        if (lastCloudinaryUrl) {
          await executeSave(lastCloudinaryUrl, operation.crop)
        } else {
          await executeUpload(operation.file, operation.crop)
        }
        return
      case 'save':
        await executeSave(operation.url, operation.crop)
        return
      case 'remove':
        await executeRemove()
        return
    }
  }

  return {
    stage,
    alertKey,
    uploadedUrl,
    isLoading,
    executeUpload,
    saveExistingAvatar,
    removeAvatar,
    retry,
  }
}
