<script setup lang="ts">
import LocaleSwitcher from '@/components/LocaleSwitcher.vue'
</script>

<template>
  <main  class=" min-h-screen bg-transparent text-tx-primary flex justify-center ">
    <div style="background: transparent !important" class="w-full max-w-[480px] min-h-screen flex flex-col bg-transparent shadow-2xl sm:border-x sm:border-border-subtle relative">
      <div class="flex justify-end px-4 pb-1 pt-3">
        <LocaleSwitcher />
      </div>
      <slot />
    </div>
  </main>
</template>
