import { computed, ref } from 'vue'
import { defineStore } from 'pinia'

import type {
  ClientProfileResponse,
  CropCoordinates,
} from '@/transport/profile.contracts'
import { cloudinaryAvatarDisplayUrl } from '@/utils/cloudinaryAvatarUrl'

export type StyleCategory = string

export type SearchRadiusKm = 3 | 5 | 10 | 25

export type AvatarSaveStatus = 'empty' | 'draft' | 'saved'

export interface OnboardingAvatarDraft {
  /** Stable ID for this particular saved upload. */
  assetId: string | null
  /** Cloudinary URL used as the editable source asset. */
  assetUrl: string | null
  /** Crop-transformed URL (or a local draft preview) shown in the UI. */
  previewUrl: string | null
  cropCoordinates: CropCoordinates | null
  status: AvatarSaveStatus
}

export const useOnboardingStore = defineStore('onboarding', () => {
  // Avatar metadata
  const avatar = ref<OnboardingAvatarDraft>({
    assetId: null,
    assetUrl: null,
    previewUrl: null,
    cropCoordinates: null,
    status: 'empty',
  })

  // Card IDs stay local to the current draft. The profile projection stores
  // semantic tags only, so restored tags cannot identify the exact images.
  const selectedStyleCategory = ref<StyleCategory>('gents')
  const persistedStyleTags = ref<string[]>([])
  const selectedStylePhotoIds = ref<string[]>([])

  // Location preferences
  const city = ref('')
  const latitude = ref<number | null>(null)
  const longitude = ref<number | null>(null)
  const searchRadiusKm = ref<SearchRadiusKm>(5)

  // Followed barbers
  const followedBarberIds = ref<string[]>([])

  // Completion state
  const isComplete = ref(false)

  const canContinueWithStyles = computed(
    () => selectedStylePhotoIds.value.length >= 3,
  )

  const canContinueWithLocation = computed(
    () => city.value.trim().length > 0,
  )

  function setAvatarSaved(
    assetId: string | null,
    assetUrl: string | null,
    cropCoordinates: CropCoordinates | null,
  ) {
    avatar.value = assetId && assetUrl
      ? {
          assetId,
          assetUrl,
          previewUrl: cloudinaryAvatarDisplayUrl(assetUrl, cropCoordinates),
          cropCoordinates,
          status: 'saved',
        }
      : {
          assetId: null,
          assetUrl: null,
          previewUrl: null,
          cropCoordinates: null,
          status: 'empty',
        }
  }

  function restorePersistedProfile(profile: ClientProfileResponse) {
    if (!profile.is_initialized) return

    // A local draft wins over the server snapshot while the user is editing.
    if (avatar.value.status !== 'draft') {
      avatar.value = profile.avatar
        ? {
            assetId: profile.avatar.asset_id,
            assetUrl: profile.avatar.avatar_url,
            previewUrl: cloudinaryAvatarDisplayUrl(
              profile.avatar.avatar_url,
              profile.avatar.crop_coordinates,
            ),
            cropCoordinates: { ...profile.avatar.crop_coordinates },
            status: 'saved',
          }
        : {
            assetId: null,
            assetUrl: null,
            previewUrl: null,
            cropCoordinates: null,
            status: 'empty',
          }
    }

    // Do not reverse-map semantic tags to arbitrary inspiration photos.
    persistedStyleTags.value = [...profile.selected_styles]
    setFollowedBarberIds(profile.followed_barber_ids ?? [])
  }

  function setFollowedBarberIds(ids: string[]) {
    followedBarberIds.value = [...new Set(ids)]
  }

  function setPersistedStyleTags(tags: string[]) {
    persistedStyleTags.value = [...tags]
  }

  function clearAvatar() {
    avatar.value = {
      assetId: null,
      assetUrl: null,
      previewUrl: null,
      cropCoordinates: null,
      status: 'empty',
    }
  }

  function setStyleCategory(category: StyleCategory) {
    selectedStyleCategory.value = category
  }

  function toggleStylePhoto(photoId: string) {
    const index = selectedStylePhotoIds.value.indexOf(photoId)

    if (index === -1) {
      selectedStylePhotoIds.value.push(photoId)
    } else {
      selectedStylePhotoIds.value.splice(index, 1)
    }
  }

  function setCity(value: string) {
    city.value = value

    // Manual city changes invalidate coordinates from an earlier location.
    latitude.value = null
    longitude.value = null
  }

  function setCoordinates(lat: number, lng: number) {
    latitude.value = lat
    longitude.value = lng
  }

  function setSearchRadius(radius: SearchRadiusKm) {
    searchRadiusKm.value = radius
  }

  function toggleFollowedBarber(barberId: string) {
    const index = followedBarberIds.value.indexOf(barberId)

    if (index === -1) {
      followedBarberIds.value.push(barberId)
    } else {
      followedBarberIds.value.splice(index, 1)
    }
  }

  function resetDraft() {
    clearAvatar()

    selectedStyleCategory.value = 'gents'
    selectedStylePhotoIds.value = []

    city.value = ''
    latitude.value = null
    longitude.value = null
    searchRadiusKm.value = 5

    followedBarberIds.value = []
    persistedStyleTags.value = []
    isComplete.value = false
  }

  return {
    avatar,
    selectedStyleCategory,
    selectedStylePhotoIds,
    persistedStyleTags,
    city,
    latitude,
    longitude,
    searchRadiusKm,
    followedBarberIds,
    isComplete,
    canContinueWithStyles,
    canContinueWithLocation,
    setAvatarSaved,
    restorePersistedProfile,
    setPersistedStyleTags,
    clearAvatar,
    setStyleCategory,
    toggleStylePhoto,
    setCity,
    setCoordinates,
    setSearchRadius,
    toggleFollowedBarber,
    setFollowedBarberIds,
    resetDraft,
  }
})
