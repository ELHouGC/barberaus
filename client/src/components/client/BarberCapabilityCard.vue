<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'

const props = defineProps<{
  isBarberProfileActive: boolean
}>()

const { t } = useI18n()
const noticeVisible = ref(false)

const title = computed(() =>
  props.isBarberProfileActive
    ? t('client.barber.existingTitle')
    : t('client.barber.newTitle'),
)
const description = computed(() =>
  props.isBarberProfileActive
    ? t('client.barber.existingDescription')
    : t('client.barber.newDescription'),
)
const actionLabel = computed(() =>
  props.isBarberProfileActive
    ? t('client.barber.switchAction')
    : t('client.barber.becomeAction'),
)
const notice = computed(() =>
  props.isBarberProfileActive
    ? t('client.barber.existingNotice')
    : t('client.barber.newNotice'),
)
</script>

<template>
  <section class="rounded-2xl border border-border-subtle bg-app-surface p-4">
    <div class="flex items-start gap-3">
      <span class="grid size-10 shrink-0 place-items-center rounded-xl bg-brand/10 text-brand">
        <svg viewBox="0 0 24 24" class="size-5" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <circle cx="6" cy="6" r="3" />
          <circle cx="6" cy="18" r="3" />
          <path d="m8 8 12 12M8 16 20 4" />
        </svg>
      </span>

      <div class="min-w-0 flex-1">
        <p class="text-[10px] font-bold uppercase tracking-[0.16em] text-brand">
          {{ t('client.barber.eyebrow') }}
        </p>
        <h2 class="mt-1 font-bold text-tx-primary">{{ title }}</h2>
        <p class="mt-1 text-sm leading-6 text-tx-secondary">{{ description }}</p>
      </div>
    </div>

    <button
      type="button"
      class="mt-4 flex min-h-11 w-full items-center justify-between rounded-xl border border-brand/40 px-4 text-sm font-bold text-brand transition hover:bg-brand/10 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-brand"
      :aria-expanded="noticeVisible"
      @click="noticeVisible = !noticeVisible"
    >
      {{ actionLabel }}
      <svg viewBox="0 0 24 24" class="size-4" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <path d="m9 18 6-6-6-6" />
      </svg>
    </button>

    <p
      v-if="noticeVisible"
      class="mt-3 rounded-xl border border-border-subtle bg-app-bg px-3 py-3 text-xs leading-5 text-tx-secondary"
      role="status"
    >
      {{ notice }}
    </p>
  </section>
</template>
