// Rendering against explicit fixtures injected into the live store; production starts empty.
import assert from 'node:assert/strict'
import { createServer } from 'vite'
import { createSSRApp } from 'vue'
import { renderToString } from 'vue/server-renderer'
import { mockIPC, clearMocks } from '@tauri-apps/api/mocks'

const server = await createServer({ server: { middlewareMode: true }, appType: 'custom' })
try {
  const { default: Detail } = await server.ssrLoadModule('/src/components/DishDetail.vue')
  const { default: App } = await server.ssrLoadModule('/src/App.vue')
  const { dishes, ingredients, dishIngredients } = await server.ssrLoadModule('/src/demo.ts')
  const { validateEdit, toLinks } = await server.ssrLoadModule('/src/edit-draft.ts')
  const { default: Editor } = await server.ssrLoadModule('/src/components/DishEditor.vue')
  const state = await server.ssrLoadModule('/src/menu-state.ts')
  assert.equal(state.dishes.length, 0, 'No fixture fallback in the production store')
  const groupRecords = ['荤菜', '素菜', '汤', '主食', '水果'].map((name, index) => ({ id: index + 1, name, position: index, fruitDefault: name === '水果' }))
  const categoryRecords = groupRecords.map(g => ({ id: g.id, name: g.name === '水果' ? '水果' : '未细分', groupId: g.id, position: 0 }))
  state.applySnapshot({ dishGroups: groupRecords, ingredientGroups: [], categories: categoryRecords, ingredients, dishIngredients, dishes: dishes.map(d => ({ id: d.id, name: d.name, image: null, cooking: d.cooking, preparation: d.preparation, minutes: d.minutes, categoryId: groupRecords.find(c => c.name === d.category)?.id ?? null })) })
  state.ready.value = true
  state.loading.value = false
  const draft = { name: '测试菜', fruit: false, categoryId: 1, minutes: '', image: null, palette: null, cooking: 2, preparation: 3, rows: [{ key: 0, ingredientId: 1, quantity: '1.500001', note: ' 中等大小 ', optional: true }] }
  const ids = ingredients.map(i => i.id)
  assert.ok(validateEdit({ ...draft, categoryId: null }, ids))
  assert.equal(validateEdit(draft, ids), null)
  for (const invalid of ['0', '-1', '1.1234567', '1e3', '1000000000000.000001', 'abc']) {
    assert.ok(validateEdit({ ...draft, rows: [{ ...draft.rows[0], quantity: invalid }] }, ids), invalid)
  }
  for (const valid of ['', '0.000001', '1000000000000']) {
    assert.equal(validateEdit({ ...draft, rows: [{ ...draft.rows[0], quantity: valid }] }, ids), null, valid)
  }
  assert.ok(validateEdit({ ...draft, rows: [] }, ids))
  assert.ok(validateEdit({ ...draft, name: ' ' }, ids))
  assert.ok(validateEdit({ ...draft, minutes: '1.5' }, ids))
  assert.ok(validateEdit({ ...draft, cooking: 6 }, ids))
  assert.ok(validateEdit({ ...draft, rows: [draft.rows[0], { ...draft.rows[0], key: 1 }] }, ids))
  assert.ok(validateEdit({ ...draft, rows: [{ ...draft.rows[0], ingredientId: 999 }] }, ids))
  assert.deepEqual(toLinks(1, draft.rows), [{ dishId: 1, ingredientId: 1, quantity: '1.500001', note: '中等大小', optional: true }])
  const editorHtml = await renderToString(createSSRApp(Editor, { dish: state.dishes[0], links: dishIngredients.filter(row => row.dishId === 1), busy: false, saveError: '' }))
  for (const text of ['保存修改', '更换图片', '食材与用量', '备料难度（食材复杂度）', '取消']) assert.ok(editorHtml.includes(text), text)
  const renderCategory = categoryId => renderToString(createSSRApp(Editor, { dish: { ...state.dishes[0], id: 0, categoryId }, links: [], busy: false, saveError: '' }))
  const initial = await renderCategory(null)
  assert.ok(initial.includes('请选择分类') && !initial.includes('>未分类</option>'))
  assert.equal((initial.match(/<select\b/g) || []).length, 2)
  assert.ok(!initial.includes('预计耗时') && !initial.includes('保存修改'))
  const fruit = await renderCategory(5)
  assert.ok(fruit.includes('预计耗时') && !fruit.includes('id="edit-ingredients-title"'))
  for (const dish of dishes) {
    const rows = dishIngredients.filter(row => row.dishId === dish.id)
    assert.deepEqual(rows.map(row => row.ingredientId).sort(), [...dish.ingredientIds].sort())
    assert.equal(new Set(rows.map(row => row.ingredientId)).size, rows.length)
    for (const row of rows) {
      assert.ok(ingredients.some(ingredient => ingredient.id === row.ingredientId && ingredient.unit))
      assert.equal(Object.hasOwn(row, 'unit'), false)
    }
    const html = await renderToString(createSSRApp(Detail, { dish, selected: false, selectedCount: 0 }))
    assert.ok(html.includes(dish.name))
    assert.ok(html.includes('加入这一餐'))
    assert.equal((html.match(/class="ingredient-description"/g) || []).length, rows.length)
  }
  const render = (id, selected = false) => renderToString(createSSRApp(Detail, {
    dish: dishes.find(dish => dish.id === id), selected, selectedCount: Number(selected),
  }))
  const tomato = await render(1)
  for (const text of ['2 个', '3 个', '中等大小', '少许', '必需食材', '可选食材']) assert.ok(tomato.includes(text), text)
  assert.ok((await render(5)).includes('1.5 根'), 'Decimal amount remains exact')
  const missing = await render(8)
  for (const text of ['未分类', '暂无图片', '耗时未填写', '用量未指定', '这道菜没有可选食材']) assert.ok(missing.includes(text), text)
  const selected = await render(1, true)
  assert.ok(selected.includes('取消选择') && selected.includes('aria-pressed="true"'))
  const { default: Card } = await server.ssrLoadModule('/src/components/DishCard.vue')
  for (const category of ['水果', '荤菜', '素菜', '汤', '主食', null]) {
    const dish = { ...state.dishes[0], category, fruit: category === '水果', minutes: 15 }
    const card = await renderToString(createSSRApp(Card, { dish, selected: false, ingredientNames: '测试食材' }))
    for (const label of ['15 分钟', '制作难度', '备料难度']) {
      assert.equal(card.includes(label), category !== '水果')
    }
  }
  const fruitDetail = await renderToString(createSSRApp(Detail, {
    dish: { ...state.dishes[0], name: '水晶梨', category: '水果', fruit: true }, selected: false, selectedCount: 0,
  }))
  for (const text of ['detail-image', '水果', '水晶梨', '熟悉的食材', '返回菜品', '修改', '加入这一餐']) assert.ok(fruitDetail.includes(text), text)
  for (const text of ['预计耗时', '食材种类', '制作难度', '备料难度', '准备这些食材']) assert.ok(!fruitDetail.includes(text), text)
  const list = await renderToString(createSSRApp(App))
  assert.ok(list.includes('>记录</button>'))
  const { default: Records } = await server.ssrLoadModule('/src/components/RecordsDialog.vue')
  const recordView = await renderToString(createSSRApp(Records))
  for (const label of ['记录日期', '保存当天记录', '开始日期', '结束日期', '文本 (.txt)', 'Markdown (.md)', 'CSV (.csv)', 'Excel (.xlsx)']) assert.ok(recordView.includes(label), label)
  const { matchingDishes, localDate, validRecordDate } = await server.ssrLoadModule('/src/record-draft.ts')
  const catalog = [{ id: 1, name: '红烧肉' }, { id: 2, name: '青椒肉丝' }, { id: 3, name: '青椒土豆丝' }, { id: 4, name: 'Pork' }]
  assert.deepEqual(matchingDishes(catalog, ' 肉 ').map(d => d.id), [1, 2])
  assert.deepEqual(matchingDishes(catalog, 'pOrK').map(d => d.id), [4])
  assert.equal(matchingDishes(catalog, '不存在').length, 0)
  assert.equal(matchingDishes(Array.from({ length: 300 }, (_, id) => ({ id, name: `肉菜${id}` })), '肉').length, 300)
  assert.equal(localDate(new Date(2026, 10, 30, 0, 1)), '2026-11-30')
  for (const date of ['0001-01-01', '2000-02-29', '2024-02-29', '9999-12-31']) assert.ok(validRecordDate(date), date)
  for (const date of ['1900-02-29', '2026-02-29', '2026-04-31', '0000-01-01', '2026-1-1', '']) assert.ok(!validRecordDate(date), date)
  assert.doesNotMatch(list, />未分类<\/button>/)
  assert.equal((list.match(/class="dish-card/g) || []).length, 8)
  const { default: Settings } = await server.ssrLoadModule('/src/components/SettingsDialog.vue')
  const settings = await renderToString(createSSRApp(Settings))
  for (const label of ['设置', '食材管理', '菜品分类', '管理食材组', '引用情况', '新增食材']) assert.ok(settings.includes(label), label)
  assert.doesNotMatch(settings, /<img\b/, 'Management lists do not request pictures')
  // Fruit presentation follows the entry mode even after moving to a normal category.
  const movedFruit = await renderToString(createSSRApp(Detail, { dish: { ...state.dishes[0], fruit: true, category: '荤菜／未细分' }, selected: false, selectedCount: 0 }))
  assert.ok(!movedFruit.includes('准备这些食材'))
  const normalInFruit = await renderToString(createSSRApp(Detail, { dish: { ...state.dishes[0], fruit: false, category: '水果／水果' }, selected: false, selectedCount: 0 }))
  assert.ok(normalInFruit.includes('准备这些食材'))
  const originalCooking = dishes[0].cooking
  state.dishes[0].cooking = 4
  assert.equal(dishes[0].cooking, originalCooking, 'Live data does not mutate test fixtures')
  const editedDetail = await renderToString(createSSRApp(Detail, { dish: state.dishes[0], selected: false, selectedCount: 0 }))
  assert.ok(editedDetail.includes('制作难度：4 / 5 星'))
  state.dishes[0].cooking = originalCooking
  state.applySnapshot({ dishGroups: [], ingredientGroups: [], categories: [], ingredients: [], dishes: [], dishIngredients: [] })
  const empty = await renderToString(createSSRApp(App))
  assert.ok(empty.includes('家的菜单，从第一道菜开始'))
  state.ready.value = false; state.loadError.value = '连接测试错误'
  assert.ok((await renderToString(createSSRApp(App))).includes('连接测试错误'))
  // Exercise the frontend request envelope and error adapter independently of rendering.
  globalThis.window = {}
  const { api, ApiError } = await server.ssrLoadModule('/src/api.ts')
  await assert.rejects(api.snapshot(), error => error instanceof ApiError && error.code === 'native_required')
  let seen
  mockIPC((command, payload) => { seen = { command, payload }; return 42 })
  globalThis.isTauri = true
  const input = { id: null, name: '接口测试', image: null, cooking: 1, preparation: 1, minutes: null, categoryId: null, rows: [{ ingredientId: 1, quantity: '0.000001', note: null, optional: false }], allowDuplicate: false }
  assert.equal(await api.saveDish(input), 42)
  assert.deepEqual(seen, { command: 'menu_request', payload: { request: { action: 'save_dish', input } } })
  await api.saveMealRecord('2026-11-30', [{ id: null, dishId: 42 }])
  assert.deepEqual(seen, { command: 'menu_request', payload: { request: { action: 'save_meal_record', date: '2026-11-30', entries: [{ id: null, dishId: 42 }] } } })
  await api.mealRecords('2026-11-01', '2026-11-30')
  assert.deepEqual(seen.payload.request, { action: 'meal_records', start: '2026-11-01', end: '2026-11-30' })
  await api.exportMealRecords('2026-11-01', '2026-11-30', 'xlsx')
  assert.deepEqual(seen, { command: 'export_meal_records', payload: { start: '2026-11-01', end: '2026-11-30', format: 'xlsx' } })
  mockIPC(() => { throw { code: 'duplicate_dish', message: '已有同名菜品' } })
  await assert.rejects(api.saveDish(input), error => error instanceof ApiError && error.code === 'duplicate_dish')
  // Catalog reload must not eagerly transfer every full-resolution picture.
  const imageSnapshot = { dishGroups: [], ingredientGroups: [], categories: [], ingredients: [], dishIngredients: [], dishes: Array.from({ length: 631 }, (_, id) => ({ id: id + 1, name: `菜${id}`, image: `images/${id}.png`, cooking: 1, preparation: 1, categoryId: null, minutes: 20 })) }
  const requests = []
  mockIPC((command, payload) => { requests.push(payload.request.action); return imageSnapshot })
  await state.reload()
  assert.deepEqual(requests, ['snapshot'])
  assert.equal(state.dishes[630].image, null)
  assert.equal(state.dishes[630].imageRef, 'images/630.png')
  const { readVisibleImage } = await server.ssrLoadModule('/src/use-menu-image.ts')
  let active = 0, peak = 0, imageCalls = 0
  mockIPC(async () => {
    imageCalls++; active++; peak = Math.max(peak, active)
    await new Promise(resolve => setTimeout(resolve, 5))
    active--
    return 'data:image/png;base64,test'
  })
  let stillVisible = true
  const loads = Array.from({ length: 30 }, (_, i) => readVisibleImage(`images/${i}.png`, () => i < 3 || stillVisible))
  stillVisible = false
  const loaded = await Promise.all(loads)
  assert.equal(peak, 3, 'IPC image reads are bounded')
  assert.equal(imageCalls, 3, 'Offscreen queued images are skipped')
  assert.equal(loaded.filter(Boolean).length, 3)
  mockIPC(() => { throw new Error('missing image') })
  assert.equal(await readVisibleImage('images/missing.png', () => true), null)
  const variants = []
  mockIPC(async (_, payload) => {
    variants.push(payload.request.action)
    await new Promise(resolve => setTimeout(resolve, 5))
    return payload.request.action === 'read_thumbnail' ? 'small' : 'original'
  })
  assert.deepEqual(await Promise.all([readVisibleImage('images/cache.png', () => true, true), readVisibleImage('images/cache.png', () => true, true)]), ['small', 'small'])
  assert.equal(await readVisibleImage('images/cache.png', () => true, true), 'small')
  assert.equal(await readVisibleImage('images/cache.png', () => true), 'original')
  assert.deepEqual(variants, ['read_thumbnail', 'read_image'], 'Cards reuse thumbnails; detail independently reads the original')
  clearMocks(); delete globalThis.window; delete globalThis.isTauri
  console.log('PASS: live-store rendering, empty/error states, exact quantities, ingredient references, and edit validation.')
} finally {
  await server.close()
}
