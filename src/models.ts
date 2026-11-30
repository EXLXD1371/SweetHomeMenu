export interface Group { id: number; name: string; position: number; fruitDefault: boolean }
export interface Category { id: number; name: string; groupId: number; position: number }
export interface Ingredient { id: number; name: string; groupId?: number | null; aliases: string[]; unit: string; image?: string | null; imageRef?: string | null; note?: string | null }
export interface DishIngredient { dishId: number; ingredientId: number; quantity: string | null; note: string | null; optional: boolean }
export interface Dish { id: number; name: string; category: string | null; categoryId?: number | null; groupId?: number | null; fruit?: boolean; cooking: number; preparation: number; minutes: number | null; ingredientIds: number[]; palette: string[] | null; image: string | null; imageRef?: string | null }
export interface StoredDish { id: number; name: string; categoryId: number | null; fruit: boolean; cooking: number; preparation: number; minutes: number | null; image: string | null }
export interface MealRecord { id: number; date: string; dishId: number | null; name: string; position: number }
export interface MealEntry { id: number | null; dishId: number | null }
export type RecordExportFormat = 'txt' | 'markdown' | 'csv' | 'xlsx'
export interface Snapshot { dishGroups: Group[]; ingredientGroups: Group[]; categories: Category[]; ingredients: Ingredient[]; dishes: StoredDish[]; dishIngredients: DishIngredient[]; mealRecords: MealRecord[] }
export interface DishInput extends Omit<StoredDish, 'id'> { id: number | null; rows: Omit<DishIngredient, 'dishId'>[]; allowDuplicate: boolean }
export interface IngredientInput { id: number | null; groupId: number | null; name: string; aliases: string[]; unit: string; image: string | null; note: string | null }
export interface MergePreview { source: Ingredient; target: Ingredient; before: DishIngredient[]; after: DishIngredient[]; dishes: { id: number; name: string }[]; aliases: string[] }
export type Entity = 'dish_group' | 'category' | 'ingredient_group' | 'dish' | 'ingredient'
export interface ManagementOperation { entity: Entity; action: 'move' | 'delete' | 'merge' | 'reorder'; ids: number[]; targetId: number | null; mergeMatching?: boolean }
export interface ManagementPreview { operation: ManagementOperation; token: string; lines: string[] }
