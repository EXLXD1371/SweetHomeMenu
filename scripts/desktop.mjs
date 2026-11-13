// Use an installed Rust toolchain, or the optional project-local development toolchain.
import { existsSync } from 'node:fs'
import { resolve, delimiter, dirname } from 'node:path'
import { spawn } from 'node:child_process'
import { createServer } from 'node:net'

// Keep Vite and the native window on the same port even if a preview is running.
async function availablePort(preferred = 5173) {
  return new Promise((resolvePort, reject) => {
    const server = createServer()
    server.once('error', error => {
      if (preferred !== 0 && error.code === 'EADDRINUSE') {
        availablePort(0).then(resolvePort, reject)
      } else {
        reject(error)
      }
    })
    server.listen({ host: '127.0.0.1', port: preferred, exclusive: true }, () => {
      const { port } = server.address()
      server.close(error => error ? reject(error) : resolvePort(port))
    })
  })
}

const env = { ...process.env }
// Windows treats PATH/Path as the same key, but Node's child-process env is an object.
// Keep only one spelling and include the Node installation that launched this script.
const pathKeys = Object.keys(env).filter(key => key.toLowerCase() === 'path')
const inheritedPath = pathKeys.map(key => env[key]).filter(Boolean).join(delimiter)
for (const key of pathKeys) delete env[key]
env.PATH = `${dirname(process.execPath)}${delimiter}${inheritedPath}`
const local = resolve('.tools/cargo/bin')
if (existsSync(resolve(local, process.platform === 'win32' ? 'cargo.exe' : 'cargo'))) {
  env.CARGO_HOME = resolve('.tools/cargo')
  env.RUSTUP_HOME = resolve('.tools/rustup')
  env.PATH = `${local}${delimiter}${env.PATH || ''}`
}
const cli = resolve('node_modules/@tauri-apps/cli/tauri.js')
const [command, ...args] = process.argv.slice(2)
const config = []
if (command === 'dev') {
  const port = await availablePort()
  if (port !== 5173) console.info(`Port 5173 is in use; starting desktop frontend on port ${port}.`)
  config.push('--config', JSON.stringify({
    build: {
      devUrl: `http://127.0.0.1:${port}`,
      beforeDevCommand: `npm run dev -- --host 127.0.0.1 --port ${port}`,
    },
  }))
}
const child = spawn(process.execPath, [cli, command, ...config, ...args], { env, stdio: 'inherit' })
child.on('error', error => { console.error(error.message); process.exitCode = 1 })
child.on('exit', code => { process.exitCode = code ?? 1 })
