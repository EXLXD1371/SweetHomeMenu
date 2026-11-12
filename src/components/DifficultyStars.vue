<script setup lang="ts">
defineProps<{ value: number; label: string }>()
</script>

<template>
  <span class="stars" role="img" :aria-label="`${label}：${value} / 5 星`">
    <svg v-for="star in 5" :key="star" :class="{ filled: star <= value }" viewBox="0 0 24 24" aria-hidden="true">
      <path d="m12 3 2.78 5.63L21 9.54l-4.5 4.39 1.06 6.2L12 17.2l-5.56 2.93 1.06-6.2L3 9.54l6.22-.91Z" />
    </svg>
  </span>
</template>
