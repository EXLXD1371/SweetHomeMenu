// Render checks for the fixture-backed views; these do not replace browser/device checks.
import assert from 'node:assert/strict'
import { createServer } from 'vite'
import { createSSRApp } from 'vue'
import { renderToString } from 'vue/server-renderer'

const server = await createServer({ server: { middlewareMode: true }, appType: 'custom' })
try {
  const { default: Detail } = await server.ssrLoadModule('/src/components/DishDetail.vue')
  const { default: App } = await server.ssrLoadModule('/src/App.vue')
  const { dishes, ingredients, dishIngredients } = await server.ssrLoadModule('/src/demo.ts')
  const { validateEdit, toLinks } = await server.ssrLoadModule('/src/edit-draft.ts')
  const { default: Editor } = await server.ssrLoadModule('/src/components/DishEditor.vue')
  const draft = { image: null, palette: null, cooking: 2, preparation: 3, rows: [{ key: 0, ingredientId: 1, quantity: '1.500001', note: ' 中等大小 ', optional: true }] }
  const ids = ingredients.map(i => i.id)
  assert.equal(validateEdit(draft, ids), null)
  for (const invalid of ['0', '-1', '1.1234567', '1e3', '1000000000000.000001', 'abc']) {
    assert.ok(validateEdit({ ...draft, rows: [{ ...draft.rows[0], quantity: invalid }] }, ids), invalid)
  }
  for (const valid of ['', '0.000001', '1000000000000']) {
    assert.equal(validateEdit({ ...draft, rows: [{ ...draft.rows[0], quantity: valid }] }, ids), null, valid)
  }
  assert.ok(validateEdit({ ...draft, rows: [] }, ids))
  assert.ok(validateEdit({ ...draft, cooking: 6 }, ids))
  assert.ok(validateEdit({ ...draft, rows: [draft.rows[0], { ...draft.rows[0], key: 1 }] }, ids))
  assert.ok(validateEdit({ ...draft, rows: [{ ...draft.rows[0], ingredientId: 999 }] }, ids))
  assert.deepEqual(toLinks(1, draft.rows), [{ dishId: 1, ingredientId: 1, quantity: '1.500001', note: '中等大小', optional: true }])
  const editorHtml = await renderToString(createSSRApp(Editor, { dish: dishes[0], links: dishIngredients.filter(row => row.dishId === 1) }))
  for (const text of ['保存修改', '更换图片', '食材与用量', '备料难度（食材复杂度）', '取消']) assert.ok(editorHtml.includes(text), text)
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
  const list = await renderToString(createSSRApp(App))
  assert.equal((list.match(/class="dish-card/g) || []).length, 8)
  const preview = await server.ssrLoadModule('/src/preview-state.ts')
  const originalCooking = dishes[0].cooking
  preview.dishes[0].cooking = 4
  assert.equal(dishes[0].cooking, originalCooking, 'Preview edits do not mutate fixtures')
  const editedDetail = await renderToString(createSSRApp(Detail, { dish: preview.dishes[0], selected: false, selectedCount: 0 }))
  assert.ok(editedDetail.includes('制作难度：4 / 5 星'))
  preview.dishes[0].cooking = originalCooking
  console.log('PASS: list/detail/editor rendering, fixture isolation, references, exact quantity boundaries, duplicate/empty ingredient validation and edit display.')
} finally {
  await server.close()
}
