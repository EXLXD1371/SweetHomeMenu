import type { DishIngredient } from './models'

export interface EditRow { key: number; ingredientId: number; quantity: string; note: string; optional: boolean }
export interface DishEdit { name: string; categoryId: number | null; fruit: boolean; minutes: string; image: string | null; palette: string[] | null; cooking: number; preparation: number; rows: EditRow[] }

export function validateEdit(draft: DishEdit, ingredientIds: number[], fruit = false): string | null {
  if (draft.categoryId === null) return '请选择分类。'
  if (!draft.name.trim()) return '请填写菜名。'
  if (draft.minutes.trim() && (!/^\d+$/.test(draft.minutes.trim()) || !Number.isSafeInteger(Number(draft.minutes)) || Number(draft.minutes) <= 0)) return '耗时需填写正整数分钟。'
  if (![draft.cooking, draft.preparation].every(n => Number.isInteger(n) && n >= 1 && n <= 5)) return '两项难度均需选择 1–5 星。'
  if (fruit) return null
  if (!draft.rows.length) return '请至少保留一种食材。'
  const used = new Set<number>()
  for (const [index, row] of draft.rows.entries()) {
    if (!ingredientIds.includes(row.ingredientId)) return `第 ${index + 1} 行请选择食材库中的食材。`
    if (used.has(row.ingredientId)) return '同一道菜不能重复添加同一种食材。'
    used.add(row.ingredientId)
    const quantity = row.quantity.trim()
    if (!quantity) continue
    if (!/^\d+(\.\d{1,6})?$/.test(quantity)) return `第 ${index + 1} 行数量需为正数，最多 6 位小数。`
    const [whole, fraction = ''] = quantity.split('.')
    const scaled = BigInt(whole!) * 1000000n + BigInt(fraction.padEnd(6, '0'))
    if (scaled <= 0n || scaled > 1000000000000000000n) return `第 ${index + 1} 行数量需大于 0 且不超过一万亿。`
  }
  return null
}

export function toLinks(dishId: number, rows: EditRow[]): DishIngredient[] {
  return rows.map(row => ({ dishId, ingredientId: row.ingredientId, quantity: row.quantity.trim() || null, note: row.note.trim() || null, optional: row.optional }))
}
