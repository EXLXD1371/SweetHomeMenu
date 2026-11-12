<script setup lang="ts">
defineProps<{ palette: string[] | null }>()
const pieces = Array.from({ length: 25 }, (_, i) => ({ x: 160 + Math.cos(i * 2.4) * Math.sqrt(i) * 13, y: 103 + Math.sin(i * 2.4) * Math.sqrt(i) * 9, angle: i * 37 }))
</script>
<template>
  <svg viewBox="0 0 320 210" aria-hidden="true">
    <ellipse cx="165" cy="119" rx="107" ry="71" fill="#243c2b" opacity=".08" />
    <ellipse cx="160" cy="104" rx="106" ry="74" fill="#faf9f3" />
    <ellipse cx="160" cy="104" rx="90" ry="60" fill="none" stroke="#e1dfd2" />
    <template v-if="palette">
      <ellipse cx="160" cy="106" rx="73" ry="46" :fill="palette[0]" opacity=".2" />
      <rect v-for="(p, i) in pieces" :key="i" :x="p.x - 13" :y="p.y - 8" width="29" height="20" rx="7" :fill="palette[i % palette.length]" :transform="`rotate(${p.angle} ${p.x} ${p.y})`" />
      <path d="M130 83l12 4m32 24l12-4m-38 21l9-5m18-39l8 4m-57 18l8 3" stroke="#426a39" stroke-width="5" stroke-linecap="round" />
    </template>
    <g v-else fill="none" stroke="#b3b9aa" stroke-width="3" stroke-linecap="round"><path d="M139 81v44m-8-44v16q8 10 16 0V81m29 0v44m0-44q-16 20 0 27" /></g>
  </svg>
</template>
