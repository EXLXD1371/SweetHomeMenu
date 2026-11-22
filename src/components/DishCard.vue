<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import type { Dish } from '../models'
import DishArt from './DishArt.vue'
import DifficultyStars from './DifficultyStars.vue'
import { useMenuImage } from '../use-menu-image'
const props = defineProps<{ dish: Dish; selected: boolean; ingredientNames: string }>()
defineEmits<{ toggle: [id: number]; detail: [id: number] }>()
const showCookingInfo = computed(() => props.dish.category !== '水果')
const imageFailed = ref(false)
const imageTarget = ref<HTMLElement | null>(null)
const imageUrl = useMenuImage(() => props.dish.imageRef ?? props.dish.image, imageTarget, true)
watch(imageUrl, () => { imageFailed.value = false })
</script>
<template>
  <article class="dish-card" :class="{ selected }">
    <div ref="imageTarget" class="dish-image" :class="`tone-${dish.id % 4}`">
      <img v-if="imageUrl && !imageFailed" :src="imageUrl" :alt="dish.name" decoding="async" @error="imageFailed = true" />
      <DishArt v-else :palette="imageFailed ? null : dish.palette" />
      <div class="card-image-toolbar">
        <span class="category-label">{{ dish.category || '未分类' }}</span>
        <label class="card-check" :class="{ checked: selected }">
          <input type="checkbox" :checked="selected" :aria-label="`选择${dish.name}`" @change="$emit('toggle', dish.id)" />
          <span aria-hidden="true">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
              <path v-if="selected" d="m6 12 4 4 8-8" />
              <path v-else d="M12 5v14M5 12h14" />
            </svg>
          </span>
        </label>
      </div>
      <span v-if="!dish.palette && !dish.image && !dish.imageRef" class="no-photo">暂无图片</span>
    </div>
    <div class="card-content">
      <div class="card-title"><h3><button @click="$emit('detail', dish.id)">{{ dish.name }}</button></h3><span v-if="showCookingInfo" class="time">{{ dish.minutes ? `${dish.minutes} 分钟` : '耗时未填写' }}</span></div>
      <p class="ingredients" :title="ingredientNames">{{ ingredientNames }}</p>
      <div v-if="showCookingInfo" class="ratings">
        <span>制作 <DifficultyStars :value="dish.cooking" label="制作难度" /></span>
        <span>备料 <DifficultyStars :value="dish.preparation" label="备料难度" /></span>
      </div>
    </div>
  </article>
</template>
