import { reactive, ref } from 'vue'
import { api, messageOf } from './api'
import type { Category, Dish, DishIngredient, Ingredient, Snapshot, Group } from './models'

export const dishes = reactive<Dish[]>([])
export const ingredients = reactive<Ingredient[]>([])
export const dishIngredients = reactive<DishIngredient[]>([])
export const categoryRecords = reactive<Category[]>([])
export const dishGroups = reactive<Group[]>([])
export const ingredientGroups = reactive<Group[]>([])
export function categoryPath(id: number | null | undefined) {
  const category = categoryRecords.find(c => c.id === id)
  return category ? `${dishGroups.find(g => g.id === category.groupId)?.name || ''}／${category.name}` : '未分类'
}
export const loading = ref(true)
export const loadError = ref('')
export const ready = ref(false)
export function isFruitCategory(id: number | null) {
  const category = categoryRecords.find(category => category.id === id)
  return dishGroups.some(group => group.id === category?.groupId && group.fruitDefault)
}
let generation = 0
export function applySnapshot(data: Snapshot) {
  dishGroups.splice(0, dishGroups.length, ...data.dishGroups)
  ingredientGroups.splice(0, ingredientGroups.length, ...data.ingredientGroups)
  categoryRecords.splice(0, categoryRecords.length, ...data.categories)
  ingredients.splice(0, ingredients.length, ...data.ingredients.map(i => ({ ...i, imageRef: i.image, image: null })))
  dishIngredients.splice(0, dishIngredients.length, ...data.dishIngredients)
  dishes.splice(0, dishes.length, ...data.dishes.map(d => ({ ...d, imageRef: d.image, image: null, palette: null,
    category: categoryPath(d.categoryId),
    groupId: data.categories.find(c => c.id === d.categoryId)?.groupId ?? null,
    ingredientIds: data.dishIngredients.filter(row => row.dishId === d.id).map(row => row.ingredientId),
  })))
}
export async function reload() {
  const current = ++generation
  loading.value = true
  try {
    const data = await api.snapshot()
    if (current !== generation) return
    applySnapshot(data); loadError.value = ''; ready.value = true
    // Images are read only by visible cards and open detail/editor dialogs.
  } catch (error) { if (current === generation) { loadError.value = messageOf(error); ready.value = false }; throw error }
  finally { if (current === generation) loading.value = false }
}
