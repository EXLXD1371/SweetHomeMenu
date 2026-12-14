// One classic local script avoids ES module CORS restrictions under file:// in WKWebView.
import { build } from 'vite'
import vue from '@vitejs/plugin-vue'
import { writeFile, access, readFile } from 'node:fs/promises'
import { resolve } from 'node:path'
const outDir = resolve('ios/generated/Web')
await build({
  configFile: false, base: './', plugins: [vue()], publicDir: false,
  define: { 'process.env.NODE_ENV': JSON.stringify('production') },
  build: {
    target: 'safari17', outDir, emptyOutDir: true,
    lib: { entry: 'src/main.ts', name: 'SweetHomeMenu', formats: ['iife'],
      fileName: () => 'app.js', cssFileName: 'app' },
  }
})
for (const file of ['app.js', 'app.css']) await access(resolve(outDir, file))
if ((await readFile(resolve(outDir, 'app.js'), 'utf8')).includes('process.env.')) {
  throw new Error('iOS WebView bundle has unresolved Node environment references')
}
await writeFile(resolve(outDir, 'index.html'), `<!doctype html>
<html lang="zh-CN">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'self' file:; style-src 'self' file: 'unsafe-inline'; img-src data: blob: file:; font-src data: file:; base-uri 'none'; form-action 'none'">
<title>家的菜单</title>
<link rel="stylesheet" href="./app.css">
<style>input:not([type=checkbox]):not([type=radio]),select,textarea{font-size:16px}</style>
</head>
<body><div id="app">正在打开本地菜单…</div><script src="./app.js"></script></body>
</html>`)
