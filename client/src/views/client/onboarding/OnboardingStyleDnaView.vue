<template>
  <div class="flex flex-1 flex-col px-4 pb-8 pt-5">
    <OnboardingStepHeader
      :step-label="t('onboarding.steps.styles')"
      layout="compact"
    />

    <div class="mt-7">
      <h1 class="text-2xl font-bold tracking-tight text-tx-primary">
        {{ t('onboarding.styleDna.title') }}
      </h1>

      <p class="mt-2 text-sm leading-6 text-tx-secondary">
        {{ t('onboarding.styleDna.description') }}
      </p>
    </div>

    <template v-if="collectionsLoading">
      <p class="mt-8 text-sm text-tx-secondary" role="status">
        {{ t('onboarding.styleDna.loadingCollections') }}
      </p>
    </template>

    <template v-else-if="collectionsError">
      <p class="mt-8 text-sm text-tx-secondary" role="alert">
        {{ t('onboarding.styleDna.collectionsError') }}
      </p>
      <button
        type="button"
        class="mt-3 self-start text-sm font-semibold text-brand underline"
        @click="loadCollections"
      >
        {{ t('onboarding.styleDna.retry') }}
      </button>
    </template>

    <template v-else-if="collections.length === 0">
      <p class="mt-8 text-sm text-tx-secondary" role="status">
        {{ t('onboarding.styleDna.emptyCatalog') }}
      </p>
    </template>

    <template v-else>
      <!-- Category tabs remain the same simple onboarding control. -->
      <div
        class="mt-8 grid grid-cols-3 rounded-xl border border-border-subtle bg-app-surface p-1"
        role="tablist"
        :aria-label="t('onboarding.styleDna.categoryLabel')"
      >
        <button
          v-for="tab in collections"
          :key="tab.collection_key"
          type="button"
          role="tab"
          :aria-selected="activeCategory === tab.collection_key"
          :class="[
            'h-10 rounded-lg text-sm transition',
            activeCategory === tab.collection_key
              ? 'bg-brand font-semibold text-app-bg'
              : 'font-medium text-tx-secondary hover:text-tx-primary',
          ]"
          @click="selectCategory(tab.collection_key)"
        >
          {{ localized(tab.display_name, tab.collection_key) }}
        </button>
      </div>

      <p class="mb-4 mt-7 text-xs font-semibold uppercase tracking-wider text-tx-muted">
        {{ t('onboarding.styleDna.galleryPrompt') }}
      </p>

      <p v-if="photosLoading" class="text-sm text-tx-secondary" role="status">
        {{ t('onboarding.styleDna.loadingPhotos') }}
      </p>

      <div v-else-if="photosError" class="mb-4" role="alert">
        <p class="text-sm text-tx-secondary">
          {{ t('onboarding.styleDna.photosError') }}
        </p>
        <button
          type="button"
          class="mt-3 text-sm font-semibold text-brand underline"
          @click="loadPhotos(activeCategory)"
        >
          {{ t('onboarding.styleDna.retry') }}
        </button>
      </div>

      <p
        v-else-if="activePhotos.length === 0"
        class="text-sm text-tx-secondary"
        role="status"
      >
        {{ t('onboarding.styleDna.emptyCollection') }}
      </p>

      <!-- Inspiration gallery: photo IDs are shared across collections. -->
      <div v-else class="columns-2 gap-3">
        <button
          v-for="photo in activePhotos"
          :key="photo.photo_id"
          type="button"
          :aria-pressed="selectedIds.includes(photo.photo_id)"
          :class="[
            'relative mb-3 block w-full break-inside-avoid overflow-hidden rounded-2xl border-2 bg-app-surface text-start transition',
            selectedIds.includes(photo.photo_id)
              ? 'border-brand'
              : 'border-transparent hover:border-border-subtle',
          ]"
          @click="onboardingStore.toggleStylePhoto(photo.photo_id)"
        >
          <img
            :src="photo.image_url"
            :alt="localized(photo.alt_text, photo.photo_id)"
            class="block h-auto w-full object-cover transition duration-300"
            loading="lazy"
          />

          <span
            v-if="selectedIds.includes(photo.photo_id)"
            class="absolute inset-0 grid place-items-center bg-black/35"
          >
            <span
              class="grid size-8 place-items-center rounded-full bg-brand font-bold text-app-bg"
              aria-hidden="true"
            >
              ✓
            </span>
          </span>
        </button>
      </div>
    </template>

    <p v-if="saveError" class="mt-4 text-sm text-red-500" role="alert">
      {{ t('onboarding.styleDna.saveError') }}
    </p>
  </div>

  <BottomAction
    :disabled="!canContinue || collections.length === 0 || collectionsLoading || photosLoading || saving"
    @click="saveAndContinue"
  >
    {{
      saving
        ? t('onboarding.styleDna.saving')
        : saveError
          ? t('onboarding.styleDna.retrySave')
          : canContinue
            ? t('onboarding.styleDna.continue')
            : t('onboarding.styleDna.selectAtLeastThree', { count: selectedIds.length })
    }}
  </BottomAction>
</template>

<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'

import BottomAction from '@/components/onboarding/BottomAction.vue'
import OnboardingStepHeader from '@/components/onboarding/OnboardingStepHeader.vue'
import { useOnboardingStore } from '@/stores/onboarding.store'
import { profileApi } from '@/transport/profile.api'
import { styleCatalogApi } from '@/transport/style-catalog.api'
import type {
  LocalizedText,
  StyleCollectionResponse,
  StylePhotoResponse,
} from '@/transport/style-catalog.contracts'

const emit = defineEmits<{
  (event: 'next'): void
}>()

const { t, locale } = useI18n()
const onboardingStore = useOnboardingStore()

const collections = ref<StyleCollectionResponse[]>([])
const activePhotos = ref<StylePhotoResponse[]>([])
const collectionsLoading = ref(false)
const collectionsError = ref(false)
const photosLoading = ref(false)
const photosError = ref(false)
const saving = ref(false)
const saveError = ref(false)
let photoRequestSequence = 0

const activeCategory = computed(
  () => onboardingStore.selectedStyleCategory,
)

const selectedIds = computed(
  () => onboardingStore.selectedStylePhotoIds,
)

const canContinue = computed(
  () => onboardingStore.canContinueWithStyles,
)

function localized(values: LocalizedText, fallback: string): string {
  return values[locale.value] ?? values.en ?? fallback
}

async function loadCollections(): Promise<void> {
  // Invalidate any prior photo request while the collection list is refreshed.
  photoRequestSequence += 1
  collectionsLoading.value = true
  collectionsError.value = false
  activePhotos.value = []
  photosError.value = false

  try {
    const response = await styleCatalogApi.getCollections()

    if (!response.success) {
      collectionsError.value = true
      collections.value = []
      return
    }

    collections.value = response.data
    if (collections.value.length === 0) {
      return
    }

    const firstCollection = collections.value[0]
    if (!firstCollection) return

    const currentIsActive = collections.value.some(
      (collection) => collection.collection_key === activeCategory.value,
    )
    const category = currentIsActive
      ? activeCategory.value
      : firstCollection.collection_key

    if (!currentIsActive) {
      onboardingStore.setStyleCategory(category)
    }

    await loadPhotos(category)
  } catch {
    collectionsError.value = true
    collections.value = []
  } finally {
    collectionsLoading.value = false
  }
}

async function loadPhotos(collectionKey: string): Promise<void> {
  const requestSequence = ++photoRequestSequence
  photosLoading.value = true
  photosError.value = false
  activePhotos.value = []

  try {
    const response = await styleCatalogApi.getPhotos(collectionKey)

    // Ignore an older request if the user switched category while it was in flight.
    if (requestSequence !== photoRequestSequence) {
      return
    }

    if (response.success) {
      activePhotos.value = response.data
    } else {
      photosError.value = true
    }
  } catch {
    if (requestSequence === photoRequestSequence) {
      photosError.value = true
    }
  } finally {
    if (requestSequence === photoRequestSequence) {
      photosLoading.value = false
    }
  }
}

function selectCategory(collectionKey: string): void {
  if (collectionKey === activeCategory.value) return
  onboardingStore.setStyleCategory(collectionKey)
  void loadPhotos(collectionKey)
}

async function saveAndContinue(): Promise<void> {
  if (!canContinue.value || saving.value) return

  saving.value = true
  saveError.value = false

  try {
    const response = await profileApi.saveStylePreferences([...selectedIds.value])

    if (!response.success) {
      saveError.value = true
      return
    }

    onboardingStore.setPersistedStyleTags(response.data.selected_styles)
    emit('next')
  } catch {
    saveError.value = true
  } finally {
    saving.value = false
  }
}

onMounted(() => {
  void loadCollections()
})
</script>
