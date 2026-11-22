<script setup lang="ts">
import UiIcon from './UiIcon.vue'
import { computed, ref, watch } from 'vue'
import type { Dish } from '../models'
import { ingredients, dishIngredients } from '../menu-state'
import DishArt from './DishArt.vue'
import DifficultyStars from './DifficultyStars.vue'
import { useMenuImage } from '../use-menu-image'

const props = defineProps<{ dish: Dish; selected: boolean; selectedCount: number }>()
defineEmits<{ back: []; toggle: [id: number]; edit: [] }>()
const isFruit = computed(() => props.dish.category === '水果')
const imageFailed = ref(false)
const imageUrl = useMenuImage(() => props.dish.imageRef ?? props.dish.image)
watch(imageUrl, () => { imageFailed.value = false })
const rows = computed(() => dishIngredients.filter(row => row.dishId === props.dish.id).map(row => ({
  ...row, ingredient: ingredients.find(ingredient => ingredient.id === row.ingredientId),
})))
const groups = computed(() => [
  { title: '必需食材', optional: false, rows: rows.value.filter(row => !row.optional) },
  { title: '可选食材', optional: true, rows: rows.value.filter(row => row.optional) },
])
</script>

<template>
  <div class="dish-detail">
    <nav class="detail-nav" aria-label="当前位置">
      <button class="text-button" @click="$emit('back')"><UiIcon name="back" />返回菜品</button>
      <button id="edit-dish-button" class="secondary" @click="$emit('edit')">修改</button>
    </nav>

    <section class="detail-hero" aria-labelledby="detail-title">
      <div class="detail-image" :class="`tone-${dish.id % 4}`">
        <img v-if="imageUrl && !imageFailed" :src="imageUrl" :alt="dish.name" @error="imageFailed = true" />
        <DishArt v-else :palette="imageFailed ? null : dish.palette" />
        <span class="detail-image-caption">{{ imageUrl && !imageFailed ? '家的味道' : dish.palette && !imageFailed ? '菜品示意图' : '暂无图片' }}</span>
      </div>
      <div class="detail-overview">
        <p class="eyebrow">A TASTE OF HOME</p>
        <span class="detail-category">{{ dish.category || '未分类' }}</span>
        <h1 id="detail-title" tabindex="-1">{{ dish.name }}</h1>
        <p class="detail-intro">熟悉的食材，喜欢的家常味道。</p>
        <template v-if="!isFruit">
          <dl class="detail-facts">
            <div><dt>预计耗时</dt><dd><strong v-if="dish.minutes">{{ dish.minutes }} <small>分钟</small></strong><span v-else>耗时未填写</span><p>准备至完成的大致时间</p></dd></div>
            <div><dt>食材种类</dt><dd><strong>{{ rows.length }} <small>种</small></strong><p>含 {{ rows.filter(row => row.optional).length }} 种可选食材</p></dd></div>
          </dl>
          <div class="detail-difficulties">
            <div><span>制作难度</span><DifficultyStars :value="dish.cooking" label="制作难度" /><small>{{ dish.cooking }} / 5</small></div>
            <div><span>备料难度</span><DifficultyStars :value="dish.preparation" label="备料难度" /><small>{{ dish.preparation }} / 5</small></div>
          </div>
          <p class="difficulty-hint">1 星最简单，5 星最难</p>
        </template>
      </div>
    </section>

    <template v-if="!isFruit">
      <section class="detail-ingredients" aria-labelledby="ingredient-heading">
        <div class="detail-section-heading"><div><p class="eyebrow">INGREDIENTS</p><h2 id="ingredient-heading">准备这些食材</h2></div><span>按原录入用量</span></div>
        <p class="detail-amount-hint">以下为这道菜记录的用量，不随就餐人数自动调整。</p>
        <div class="ingredient-groups">
          <section v-for="group in groups" :key="group.title" class="ingredient-group" :class="{ optional: group.optional }" :aria-label="group.title">
            <h3>{{ group.title }} <span>{{ group.rows.length }} 种</span></h3>
            <ul v-if="group.rows.length" class="ingredient-rows">
              <li v-for="row in group.rows" :key="row.ingredientId">
                <div class="ingredient-description"><strong>{{ row.ingredient?.name || '食材信息缺失' }}</strong><p v-if="row.quantity && row.note">{{ row.note }}</p></div>
                <span class="ingredient-amount" :class="{ unspecified: !row.quantity && !row.note }">{{ row.quantity ? `${row.quantity} ${row.ingredient?.unit || '单位缺失'}` : row.note || '用量未指定' }}</span>
              </li>
            </ul>
            <p v-else class="ingredient-none">{{ group.optional ? '这道菜没有可选食材。' : '暂无必需食材记录。' }}</p>
            <p v-if="group.optional && group.rows.length" class="optional-hint">按喜好添加，可选食材单独标记。</p>
          </section>
        </div>
      </section>
      <p class="collection-footer">把喜欢的味道，放进这一餐 <span aria-hidden="true">✳</span></p>
    </template>
    <footer class="selection-bar detail-selection-bar">
      <div class="selection-inner"><div class="selection-summary"><div><strong>{{ selected ? '这道菜已加入这一餐' : '今天，就吃这道菜吧' }}</strong><small role="status">这一餐已选 {{ selectedCount }} 道菜</small></div></div><button class="primary detail-select-button" :aria-pressed="selected" @click="$emit('toggle', dish.id)">{{ selected ? '取消选择' : '加入这一餐' }} <UiIcon :name="selected ? 'check' : 'plus'" /></button></div>
    </footer>
  </div>
</template>
