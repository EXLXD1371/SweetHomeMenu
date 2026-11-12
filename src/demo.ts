// View-only fixtures. Replace with IPC response data when the native layer is implemented.
export interface Ingredient { id: number; name: string; aliases: string[] }
export interface Dish { id: number; name: string; category: string | null; cooking: number; preparation: number; minutes: number | null; ingredientIds: number[]; palette: string[] | null; image: string | null }
export const ingredients: Ingredient[] = [
  { id: 1, name: '番茄', aliases: ['西红柿'] }, { id: 2, name: '鸡蛋', aliases: [] },
  { id: 3, name: '猪肉', aliases: ['五花肉'] }, { id: 4, name: '西兰花', aliases: ['青花菜'] },
  { id: 5, name: '虾仁', aliases: ['虾'] }, { id: 6, name: '黄瓜', aliases: [] },
  { id: 7, name: '排骨', aliases: [] }, { id: 8, name: '玉米', aliases: ['苞米'] },
  { id: 9, name: '米饭', aliases: ['大米'] }, { id: 10, name: '土豆', aliases: ['马铃薯'] },
  { id: 11, name: '青椒', aliases: [] }, { id: 12, name: '葱', aliases: ['小葱'] },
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
