export interface Category { id: number; name: string }
export interface Ingredient { id: number; name: string; aliases: string[]; unit: string; image?: string | null; imageRef?: string | null; note?: string | null }
export interface DishIngredient { dishId: number; ingredientId: number; quantity: string | null; note: string | null; optional: boolean }
export interface Dish { id: number; name: string; category: string | null; categoryId?: number | null; cooking: number; preparation: number; minutes: number | null; ingredientIds: number[]; palette: string[] | null; image: string | null; imageRef?: string | null }
export interface StoredDish { id: number; name: string; categoryId: number | null; cooking: number; preparation: number; minutes: number | null; image: string | null }
export interface Snapshot { categories: Category[]; ingredients: Ingredient[]; dishes: StoredDish[]; dishIngredients: DishIngredient[] }
export interface DishInput extends Omit<StoredDish, 'id'> { id: number | null; rows: Omit<DishIngredient, 'dishId'>[]; allowDuplicate: boolean }
export interface IngredientInput { id: number | null; name: string; aliases: string[]; unit: string; image: string | null; note: string | null }
export interface MergePreview { source: Ingredient; target: Ingredient; before: DishIngredient[]; after: DishIngredient[]; dishes: Category[]; aliases: string[] }
