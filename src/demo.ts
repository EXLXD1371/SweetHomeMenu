// View-only fixtures. Replace with IPC response data when the native layer is implemented.
export interface Ingredient { id: number; name: string; aliases: string[]; unit: string }
export interface DishIngredient { dishId: number; ingredientId: number; quantity: string | null; note: string | null; optional: boolean }
export interface Dish { id: number; name: string; category: string | null; cooking: number; preparation: number; minutes: number | null; ingredientIds: number[]; palette: string[] | null; image: string | null }
export const ingredients: Ingredient[] = [
  { id: 1, name: '番茄', aliases: ['西红柿'], unit: '个' }, { id: 2, name: '鸡蛋', aliases: [], unit: '个' },
  { id: 3, name: '猪肉', aliases: ['五花肉'], unit: '克' }, { id: 4, name: '西兰花', aliases: ['青花菜'], unit: '克' },
  { id: 5, name: '虾仁', aliases: ['虾'], unit: '克' }, { id: 6, name: '黄瓜', aliases: [], unit: '根' },
  { id: 7, name: '排骨', aliases: [], unit: '克' }, { id: 8, name: '玉米', aliases: ['苞米'], unit: '根' },
  { id: 9, name: '米饭', aliases: ['大米'], unit: '克' }, { id: 10, name: '土豆', aliases: ['马铃薯'], unit: '个' },
  { id: 11, name: '青椒', aliases: [], unit: '个' }, { id: 12, name: '葱', aliases: ['小葱'], unit: '克' },
]
// Illustrative amounts only, not complete cooking recipes. Units belong to ingredients.
export const dishIngredients: DishIngredient[] = [
  { dishId: 1, ingredientId: 1, quantity: '2', note: '中等大小', optional: false },
  { dishId: 1, ingredientId: 2, quantity: '3', note: null, optional: false },
  { dishId: 1, ingredientId: 12, quantity: null, note: '少许', optional: true },
  { dishId: 2, ingredientId: 3, quantity: '500', note: '五花肉', optional: false },
  { dishId: 2, ingredientId: 12, quantity: '10', note: null, optional: true },
  { dishId: 3, ingredientId: 4, quantity: '250', note: null, optional: false },
  { dishId: 3, ingredientId: 5, quantity: '150', note: null, optional: false },
  { dishId: 4, ingredientId: 6, quantity: '2', note: null, optional: false },
  { dishId: 5, ingredientId: 7, quantity: '500', note: null, optional: false },
  { dishId: 5, ingredientId: 8, quantity: '1.5', note: null, optional: false },
  { dishId: 5, ingredientId: 12, quantity: null, note: '适量', optional: true },
  { dishId: 6, ingredientId: 2, quantity: '2', note: null, optional: false },
  { dishId: 6, ingredientId: 9, quantity: '300', note: null, optional: false },
  { dishId: 6, ingredientId: 12, quantity: '5', note: '可按喜好调整', optional: false },
  { dishId: 7, ingredientId: 10, quantity: '2', note: null, optional: false },
  { dishId: 7, ingredientId: 11, quantity: '1', note: null, optional: false },
  { dishId: 8, ingredientId: 2, quantity: '2', note: null, optional: false },
  { dishId: 8, ingredientId: 12, quantity: null, note: null, optional: false },
]
export const dishes: Dish[] = [
  { id: 1, name: '番茄炒蛋', category: '素菜', cooking: 1, preparation: 1, minutes: 15, ingredientIds: [1, 2, 12], palette: ['#d95839', '#efc65e', '#df6844'], image: null },
  { id: 2, name: '家常红烧肉', category: '荤菜', cooking: 3, preparation: 2, minutes: 60, ingredientIds: [3, 12], palette: ['#995030', '#bb7345', '#80452b'], image: null },
  { id: 3, name: '西兰花炒虾仁', category: '荤菜', cooking: 2, preparation: 2, minutes: 20, ingredientIds: [4, 5], palette: ['#56824b', '#e8b9a0', '#779647'], image: null },
  { id: 4, name: '清爽拍黄瓜', category: '素菜', cooking: 1, preparation: 1, minutes: 10, ingredientIds: [6], palette: ['#73924d', '#a9bd77', '#547843'], image: null },
  { id: 5, name: '玉米排骨汤', category: '汤', cooking: 2, preparation: 2, minutes: 90, ingredientIds: [7, 8, 12], palette: ['#e2b950', '#c5a589', '#f0cd6e'], image: null },
  { id: 6, name: '葱香蛋炒饭', category: '主食', cooking: 1, preparation: 1, minutes: 15, ingredientIds: [2, 9, 12], palette: ['#e7ca88', '#f0dcab', '#c9b476'], image: null },
  { id: 7, name: '青椒土豆丝', category: '素菜', cooking: 2, preparation: 2, minutes: 20, ingredientIds: [10, 11], palette: ['#d9bd72', '#86a35a', '#edd798'], image: null },
  { id: 8, name: '小葱煎蛋', category: null, cooking: 1, preparation: 1, minutes: null, ingredientIds: [2, 12], palette: null, image: null },
]
