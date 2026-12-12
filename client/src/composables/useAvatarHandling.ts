import { ref, computed, onBeforeUnmount } from 'vue'
import { useAvatarUpload } from '@/composables/useAvatarUpload'
import type { CropCoordinates } from '@/transport/profile.contracts'
import { useOnboardingStore } from '@/stores/onboarding.store'
import { cloudinaryAvatarDisplayUrl } from '@/utils/cloudinaryAvatarUrl'

export function useAvatarHandling() {
  const onboardingStore = useOnboardingStore()

  // Keep the original Cloudinary asset separate from the crop-transformed URL
  // used by AvatarPicker. Re-cropping must always start from the original.
  const persistedAssetId = ref<string | null>(onboardingStore.avatar.assetId)
  const persistedAssetUrl = ref<string | null>(
    onboardingStore.avatar.assetUrl ??
      (onboardingStore.avatar.status === 'saved'
        ? onboardingStore.avatar.previewUrl
        : null),
  )
  const displayPreviewUrl = ref<string | null>(onboardingStore.avatar.previewUrl)
  const pendingCropData = ref<CropCoordinates | null>(
    onboardingStore.avatar.cropCoordinates
      ? { ...onboardingStore.avatar.cropCoordinates }
      : null,
  )

  const sourceSheetOpen = ref(false)
  const cropSource = ref<string | null>(null)
  const validationErrorKey = ref<string | null>(null)
  const avatarDebugMessage = ref<string | null>(null)

  const pendingRawFile = ref<File | null>(null)
  const cropCandidateFile = ref<File | null>(null)
  const pendingCropUpdate = ref(false)
  const pendingRemoval = ref(false)

  const cropSourceObjectUrl = ref<string | null>(null)
  const displayPreviewObjectUrl = ref<string | null>(null)

  const {
    stage,
    alertKey,
    uploadedUrl,
    uploadedAssetId,
    isLoading,
    executeUpload,
    saveExistingAvatar,
    removeAvatar,
    retry,
  } = useAvatarUpload()

  const visibleErrorKey = computed(
    () => validationErrorKey.value ?? alertKey.value,
  )

  function releaseCropSourceObjectUrl(preserveUrl?: string) {
    const url = cropSourceObjectUrl.value
    cropSourceObjectUrl.value = null
    if (url && url !== preserveUrl) URL.revokeObjectURL(url)
  }

  function setDisplayPreviewUrl(url: string | null) {
    const previousOwnedUrl = displayPreviewObjectUrl.value
    if (previousOwnedUrl && previousOwnedUrl !== url) {
      URL.revokeObjectURL(previousOwnedUrl)
    }
    displayPreviewUrl.value = url
    displayPreviewObjectUrl.value = url?.startsWith('blob:') ? url : null
  }

  function fileToDataUrl(file: File): Promise<string> {
    return new Promise((resolve, reject) => {
      const reader = new FileReader()
      reader.onload = () => {
        if (typeof reader.result !== 'string') {
          reject(new Error('No image data was returned'))
          return
        }
        resolve(reader.result)
      }
      reader.onerror = () => reject(reader.error ?? new Error('Failed to read image'))
      reader.readAsDataURL(file)
    })
  }

  async function openCropperForFile(file: File) {
    try {
      validationErrorKey.value = null
      const previewUrl = await fileToDataUrl(file)
      cropCandidateFile.value = file
      cropSource.value = previewUrl
    } catch (error) {
      console.error('[Avatar] Failed to prepare selected image:', error)
      avatarDebugMessage.value = `Could not prepare image: ${
        error instanceof Error ? error.message : String(error)
      }`
    }
  }

  function closeCropper() {
    cropSource.value = null
    cropCandidateFile.value = null
    releaseCropSourceObjectUrl()
  }

  function handleAvatarClick() {
    if (isLoading.value) return
    validationErrorKey.value = null

    if (pendingRawFile.value) {
      void openCropperForFile(pendingRawFile.value)
      return
    }

    if (!persistedAssetUrl.value) {
      sourceSheetOpen.value = true
      return
    }

    releaseCropSourceObjectUrl()
    cropCandidateFile.value = null
    // Use the original URL, not the crop-transformed preview.
    cropSource.value = persistedAssetUrl.value
  }

  function cancelCropper() {
    closeCropper()
  }

  function handleReselectAvatar() {
    closeCropper()
    sourceSheetOpen.value = true
  }

  function onCropSavedLocally(payload: {
    cropData: CropCoordinates
    previewUrl: string
  }) {
    const candidateFile = cropCandidateFile.value
    releaseCropSourceObjectUrl(payload.previewUrl)

    cropSource.value = null
    cropCandidateFile.value = null

    if (candidateFile) {
      pendingRawFile.value = candidateFile
      pendingCropUpdate.value = false
      pendingRemoval.value = false
    } else if (persistedAssetUrl.value) {
      // Re-cropping an existing asset changes metadata only; no second
      // Cloudinary upload is needed.
      pendingCropUpdate.value = true
      pendingRemoval.value = false
    }

    pendingCropData.value = { ...payload.cropData }
    setDisplayPreviewUrl(payload.previewUrl)
    validationErrorKey.value = null
  }

  function handleRemoveAvatar() {
    const removingUnsavedReplacement =
      cropCandidateFile.value !== null || pendingRawFile.value !== null

    closeCropper()
    pendingRawFile.value = null
    cropCandidateFile.value = null
    pendingCropUpdate.value = false
    validationErrorKey.value = null
    sourceSheetOpen.value = false

    if (removingUnsavedReplacement) {
      // Remove from the cropper while a replacement is still local means
      // discard that draft. It must not delete the previously saved photo.
      pendingRemoval.value = false
      pendingCropData.value = onboardingStore.avatar.cropCoordinates
        ? { ...onboardingStore.avatar.cropCoordinates }
        : null
      setDisplayPreviewUrl(onboardingStore.avatar.previewUrl)
      return
    }

    // With no replacement draft open, Remove is the explicit permanent
    // deletion action for the currently saved photo.
    setDisplayPreviewUrl(null)
    pendingCropData.value = null
    pendingRemoval.value =
      persistedAssetId.value !== null && persistedAssetUrl.value !== null
  }

  function resetState() {
    // Discard an unsaved edit without touching the persisted profile.
    closeCropper()
    pendingRawFile.value = null
    cropCandidateFile.value = null
    pendingCropUpdate.value = false
    pendingRemoval.value = false
    pendingCropData.value = onboardingStore.avatar.cropCoordinates
      ? { ...onboardingStore.avatar.cropCoordinates }
      : null
    setDisplayPreviewUrl(onboardingStore.avatar.previewUrl)
    validationErrorKey.value = null
    sourceSheetOpen.value = false
  }

  function markAvatarSaved(
    assetId: string | null,
    assetUrl: string | null,
    crop: CropCoordinates | null,
  ) {
    persistedAssetId.value = assetId
    persistedAssetUrl.value = assetUrl
    pendingRawFile.value = null
    cropCandidateFile.value = null
    pendingCropUpdate.value = false
    pendingRemoval.value = false
    pendingCropData.value = crop ? { ...crop } : null
    setDisplayPreviewUrl(
      assetUrl ? cloudinaryAvatarDisplayUrl(assetUrl, crop) : null,
    )
  }

  function markAvatarRemoved() {
    persistedAssetId.value = null
    persistedAssetUrl.value = null
    pendingRawFile.value = null
    cropCandidateFile.value = null
    pendingCropUpdate.value = false
    pendingRemoval.value = false
    pendingCropData.value = null
    setDisplayPreviewUrl(null)
  }

  onBeforeUnmount(() => {
    const urls = new Set([
      cropSourceObjectUrl.value,
      displayPreviewObjectUrl.value,
    ])
    for (const url of urls) {
      if (url) URL.revokeObjectURL(url)
    }
    cropSourceObjectUrl.value = null
    displayPreviewObjectUrl.value = null
  })

  return {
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
    closeCropper,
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
  }
}
