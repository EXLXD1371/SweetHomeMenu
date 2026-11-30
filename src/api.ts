import { invoke, isTauri } from '@tauri-apps/api/core'
import type { DishInput, IngredientInput, MergePreview, Snapshot, Entity, ManagementOperation, ManagementPreview, MealRecord, MealEntry, RecordExportFormat } from './models'
export class ApiError extends Error {
  constructor(public code: string, message: string) { super(message) }
}
export function messageOf(error: unknown): string { return error instanceof Error ? error.message : '操作失败，请重试。' }
export async function request<T>(action: string, args: object = {}): Promise<T> {
  if (!isTauri()) throw new ApiError('native_required', '请从家的菜单桌面应用打开。本页无法连接本地数据库。')
  try { return await invoke<T>('menu_request', { request: { action, ...args } }) }
  catch (error) {
    const e = error as { code?: string; message?: string }
    throw new ApiError(e?.code || 'connection', e?.message || String(error))
  }
}
export const api = {
  snapshot: () => request<Snapshot>('snapshot'),
  mealRecords: (start: string, end: string) => request<MealRecord[]>('meal_records', { start, end }),
  mealDates: () => request<string[]>('meal_dates'),
  saveMealRecord: (date: string, entries: MealEntry[]) => request<MealRecord[]>('save_meal_record', { date, entries }),
  exportMealRecords: async (start: string, end: string, format: RecordExportFormat) => {
    try { return await invoke<string | null>('export_meal_records', { start, end, format }) }
    catch (error) { const e = error as { code?: string; message?: string }; throw new ApiError(e?.code || 'export', e?.message || String(error)) }
  },
  saveGroup: (entity: Entity, id: number | null, name: string) => request<number>('save_group', { entity, id, name }),
  saveSubcategory: (id: number | null, name: string, groupId: number) => request<number>('save_subcategory', { id, name, groupId }),
  previewManagement: (operation: ManagementOperation) => request<ManagementPreview>('preview_management', { operation }),
  executeManagement: (preview: ManagementPreview) => request<void>('execute_management', { preview }),
  saveDish: (input: DishInput) => request<number>('save_dish', { input }),
  deleteDish: (id: number) => request<void>('delete_dish', { id }),
  saveIngredient: (input: IngredientInput) => request<number>('save_ingredient', { input }),
  deleteIngredient: (id: number) => request<void>('delete_ingredient', { id }),
  saveCategory: (id: number | null, name: string) => request<number>('save_category', { id, name }),
  deleteCategory: (id: number) => request<void>('delete_category', { id }),
  previewMerge: (source: number, target: number) => request<MergePreview>('preview_merge', { source, target }),
  merge: (preview: MergePreview) => request<void>('merge_ingredients', { preview }),
  summary: (ids: number[]) => request<{ text: string }>('summarize', { ids }),
  image: (reference: string) => request<string>('read_image', { reference }),
  thumbnail: (reference: string) => request<string>('read_thumbnail', { reference }),
}
