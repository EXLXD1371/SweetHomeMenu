import { reactive } from 'vue'
import { dishes as fixtures, dishIngredients as links } from './demo'

// Session-only preview state. No database or persistent image storage is connected.
export const dishes = reactive(fixtures.map(dish => ({ ...dish, ingredientIds: [...dish.ingredientIds] })))
export const dishIngredients = reactive(links.map(row => ({ ...row })))
