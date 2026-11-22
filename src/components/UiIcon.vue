<script setup lang="ts">
defineProps<{ name: 'plus' | 'close' | 'back' | 'next' | 'up' | 'check' }>()
const paths = { up: 'M12 20V4m-7 7 7-7 7 7', plus: 'M12 5v14M5 12h14', close: 'm6 6 12 12M18 6 6 18', back: 'm10 5-7 7 7 7M3 12h18', next: 'm14 5 7 7-7 7M3 12h18', check: 'm5 12 4 4L19 6' }
</script>
<template><svg class="ui-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path :d="paths[name]" /></svg></template>
