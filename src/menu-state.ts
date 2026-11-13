import { reactive, ref } from 'vue'
import { api, messageOf } from './api'
import type { Category, Dish, DishIngredient, Ingredient, Snapshot } from './models'

export const dishes = reactive<Dish[]>([])
export const ingredients = reactive<Ingredient[]>([])
export const dishIngredients = reactive<DishIngredient[]>([])
export const categoryRecords = reactive<Category[]>([])
export const loading = ref(true)
export const loadError = ref('')
export const ready = ref(false)
let generation = 0
export function applySnapshot(data: Snapshot) {
  categoryRecords.splice(0, categoryRecords.length, ...data.categories)
  ingredients.splice(0, ingredients.length, ...data.ingredients.map(i => ({ ...i, imageRef: i.image, image: null })))
  dishIngredients.splice(0, dishIngredients.length, ...data.dishIngredients)
  dishes.splice(0, dishes.length, ...data.dishes.map(d => ({ ...d, imageRef: d.image, image: null, palette: null,
    category: data.categories.find(c => c.id === d.categoryId)?.name || null,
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
    // A missing image must not prevent reading or editing the menu.
    const cache = new Map<string, Promise<string | null>>()
    for (const item of [...dishes, ...ingredients]) {
      if (!item.imageRef) continue
      let image = cache.get(item.imageRef)
      if (!image) { image = api.image(item.imageRef).catch(() => null); cache.set(item.imageRef, image) }
      void image.then(url => { if (current === generation) item.image = url })
    }
  } catch (error) { if (current === generation) { loadError.value = messageOf(error); ready.value = false }; throw error }
  finally { if (current === generation) loading.value = false }
}
