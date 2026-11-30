import type { Dish } from './models'

export function localDate(now = new Date()): string {
  return `${String(now.getFullYear()).padStart(4, '0')}-${String(now.getMonth() + 1).padStart(2, '0')}-${String(now.getDate()).padStart(2, '0')}`
}
export function matchingDishes(dishes: Dish[], query: string): Dish[] {
  const term = query.trim().toLocaleLowerCase()
  return dishes.filter(dish => dish.name.toLocaleLowerCase().includes(term))
}
export function validRecordDate(value: string): boolean {
  if (!/^[0-9]{4}-[0-9]{2}-[0-9]{2}$/.test(value) || value < '0001-01-01') return false
  const date = new Date(`${value}T12:00:00`)
  return Number.isFinite(date.getTime()) && localDate(date) === value
}
