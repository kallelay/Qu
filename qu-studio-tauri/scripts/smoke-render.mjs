// Smoke test for the built Studio frontend: serve dist/, load it in
// headless Chromium, and fail unless the app actually mounts and every
// top-level tab opens without crashing it.
//
// Qu Studio 0.4.4 shipped opening to a blank dark window: two copies of
// React in the bundle (see vite.config.ts `dedupe`) crashed React at mount,
// and nothing between `vite build` and the installer ever loaded the page.
// Outside Tauri there is no IPC, so errors about __TAURI_IPC__/__TAURI_
// METADATA__ are expected and ignored; anything else thrown at load fails.
//
//   npx vite build && node scripts/smoke-render.mjs
import { createServer } from 'node:http'
import { readFile } from 'node:fs/promises'
import { extname, join, normalize } from 'node:path'
import { fileURLToPath } from 'node:url'
import { chromium } from 'playwright'

const root = fileURLToPath(new URL('../dist/', import.meta.url))
const types = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.svg': 'image/svg+xml', '.wasm': 'application/wasm', '.json': 'application/json', '.ttf': 'font/ttf', '.woff2': 'font/woff2' }
const server = createServer(async (req, res) => {
  const rel = normalize(decodeURIComponent(new URL(req.url, 'http://x').pathname)).replace(/^[\\/]+/, '')
  try {
    const file = rel && rel !== '.' ? rel : 'index.html'
    const body = await readFile(join(root, file))
    res.writeHead(200, { 'content-type': types[extname(file)] || 'application/octet-stream' })
    res.end(body)
  } catch {
    res.writeHead(404)
    res.end()
  }
}).listen(0)
const port = server.address().port

const browser = await chromium.launch(process.env.CHROMIUM_PATH ? { executablePath: process.env.CHROMIUM_PATH } : {})
const page = await browser.newPage({ viewport: { width: 1400, height: 900 } })
const failures = []
const expected = (s) => /__TAURI_IPC__|__TAURI_METADATA__|Tauri invoke error/.test(s)
page.on('pageerror', (e) => { if (!expected(String(e))) failures.push(String(e.stack || e)) })
page.on('console', (m) => { if (m.type() === 'error' && !expected(m.text())) failures.push(m.text()) })
await page.goto(`http://localhost:${port}/`, { waitUntil: 'load' })
await page.waitForTimeout(3000)
const rendered = () => page.evaluate(() => (document.getElementById('root')?.innerHTML.length ?? 0) > 1000)
const mounted = await rendered()
// Every top-level mode, not just the first screen: 0.4.5's Interactive tab
// crashed React (a CommonJS default import, see PlotViewer.tsx) and left a
// black window while the start page was fine.
const TABS = ['Code', 'DSP', 'Designer', 'Interactive', 'ML', 'SeriPlot', 'Files']
if (mounted) {
  for (const tab of TABS) {
    const before = failures.length
    await page.getByText(tab, { exact: true }).first().click({ timeout: 5000 }).catch((e) => failures.push(`could not click the ${tab} tab: ${e.message.split('\n')[0]}`))
    await page.waitForTimeout(1200)
    if (!(await rendered())) { failures.push(`the ${tab} tab left #root empty`); break }
    if (failures.length > before) failures[before] = `[${tab} tab] ` + failures[before]
  }
}
// File viewers: drop an SVG (with a script and an onload handler that must
// NOT survive), a PDF, a .qu file and an unsupported file onto the window
// the way a browser delivers them (HTML5 drop; Tauri's native file-drop
// feeds the same openers). Back on the Code tab first.
let viewerChecks = 0
if (mounted) {
  const check = async (label, fn) => {
    try { await fn(); viewerChecks++ } catch (e) { failures.push(`[viewers] ${label}: ${String(e.message || e).split('\n')[0]}`) }
  }
  await page.getByText('Code', { exact: true }).first().click({ timeout: 5000 }).catch(() => {})
  await page.waitForTimeout(500)
  const drop = (files, kind = 'drop') => page.evaluate(({ files, kind }) => {
    const dt = new DataTransfer()
    for (const f of files) dt.items.add(new File([f.body], f.name, { type: f.type }))
    window.dispatchEvent(new DragEvent(kind, { dataTransfer: dt, bubbles: true, cancelable: true }))
  }, { files, kind })

  await check('drop overlay appears on dragenter', async () => {
    await drop([{ name: 'x.svg', body: '<svg/>', type: 'image/svg+xml' }], 'dragenter')
    await page.waitForSelector('[data-testid=drop-overlay]', { timeout: 3000 })
  })
  const evil = '<svg xmlns="http://www.w3.org/2000/svg" width="200" height="100" onload="window.__pwned=1"><script>window.__pwned=2</script><foreignObject><div>x</div></foreignObject><rect id="ok" width="200" height="100" fill="red" onclick="window.__pwned=3"/></svg>'
  await check('svg drop renders sanitised in the viewer', async () => {
    await drop([{ name: 'evil.svg', body: evil, type: 'image/svg+xml' }])
    await page.waitForSelector('[data-testid=svg-viewer] svg rect#ok', { timeout: 5000 })
    const html = await page.evaluate(() => document.querySelector('[data-testid=svg-viewer]').innerHTML)
    if (/<script|onload|onclick|foreignObject/i.test(html)) throw new Error('unsanitised markup survived: ' + html.slice(0, 200))
    if (await page.evaluate(() => window.__pwned)) throw new Error('script inside the SVG executed')
    if (await page.locator('[data-testid=drop-overlay]').count()) throw new Error('overlay stuck after drop')
  })
  await check('svg viewer zooms with the wheel and fits', async () => {
    const stage = page.locator('.qu-viewer-stage').first()
    const before = await page.locator('.qu-viewer-zoom').first().innerText()
    const box = await stage.boundingBox()
    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2)
    await page.mouse.wheel(0, -400)
    await page.waitForTimeout(200)
    const after = await page.locator('.qu-viewer-zoom').first().innerText()
    if (before === after) throw new Error(`wheel did not change zoom (${before})`)
    await page.getByText('100%', { exact: true }).first().click()
    await page.waitForTimeout(400)
    if ((await page.locator('.qu-viewer-zoom').first().innerText()) !== '100%') throw new Error('100% button did not give 100%')
  })
  await check('view source opens the svg as a text tab', async () => {
    await page.getByText('View source').first().click()
    await page.waitForSelector('.monaco-editor', { timeout: 15000 })
    if (!(await page.getByText('evil.svg (source)').count())) throw new Error('no "(source)" tab')
  })
  await check('pdf drop shows the viewer (embed or fallback)', async () => {
    await drop([{ name: 'doc.pdf', body: '%PDF-1.4\n1 0 obj<<>>endobj\ntrailer<<>>\n%%EOF', type: 'application/pdf' }])
    await page.waitForSelector('[data-testid=pdf-viewer]', { timeout: 5000 })
    const ok = await page.evaluate(() => !!document.querySelector('[data-testid=pdf-viewer] embed, [data-testid=pdf-viewer] .qu-viewer-fallback'))
    if (!ok) throw new Error('neither embed nor fallback rendered')
  })
  await check('unsupported file is refused with a toast naming it', async () => {
    await drop([{ name: 'virus.exe', body: 'MZ', type: 'application/octet-stream' }])
    await page.waitForSelector('.qu-toast:has-text("virus.exe")', { timeout: 3000 })
  })
  await check('a .qu drop opens an editor tab', async () => {
    await drop([{ name: 'dropped_script.qu', body: 'x = 1\nprint(x)\n', type: 'text/plain' }])
    await page.waitForSelector('[role=tab]:has-text("dropped_script.qu")', { timeout: 5000 })
  })
}

// Unsaved work and runs, against a stand-in for the Tauri side: a small
// in-memory disk and an interpreter that answers when told to, behind
// `__TAURI_IPC__`, so the real paths (open a folder, save, reload, the close
// question, Run) run in the browser.
let workChecks = 0
if (mounted) {
  const context = await browser.newContext({ viewport: { width: 1400, height: 900 } })
  const work = await context.newPage()
  work.on('pageerror', (e) => { if (!expected(String(e))) failures.push('[work] ' + String(e.stack || e)) })
  await work.addInitScript(() => {
    const disk = {
      '/w/alpha.qu': 'a = 1\n', '/w/beta.qu': 'b = 2\n', '/w/sub/deep.qu': 'd = 4\n',
      // Mostly CRLF with some LF, as an editor or a merge leaves it.
      '/w/mixed.qu': Array.from({ length: 40 }, (_, i) => `v${i + 1} = 1${i % 5 ? '\r\n' : '\n'}`).join(''),
      '/w/pic.svg': '<svg xmlns="http://www.w3.org/2000/svg" width="9" height="9"><rect width="9" height="9"/></svg>',
    }
    const listeners = {}
    const calls = []
    window.__mock = {
      disk, calls, saveAs: null, runs: [], stops: [],
      finishRun: (more) => window.__mock.runs.at(-1).reply({
        success: true, output: '', error: null, elapsed_ms: 1, plots: [], variables: [], data: [], reports: [],
        output_lines: 0, report_paths: [], ended: false, ...more,
      }),
      emit: (event) => (listeners[event] || []).forEach((h) => window['_' + h]({ event, payload: null, windowLabel: 'main', id: 1 })),
    }
    const list = (dir) => {
      const seen = new Map()
      for (const path of Object.keys(disk)) {
        if (!path.startsWith(dir + '/')) continue
        const [name, ...rest] = path.slice(dir.length + 1).split('/')
        seen.set(name, { name, is_dir: rest.length > 0, size: null, path: dir + '/' + name })
      }
      return [...seen.values()]
    }
    window.__TAURI_METADATA__ = { __currentWindow: { label: 'main' }, __windows: [{ label: 'main' }] }
    window.__TAURI_IPC__ = (m) => {
      const reply = (value) => setTimeout(() => window['_' + m.callback](value), 0)
      const fail = (value) => setTimeout(() => window['_' + m.error](value), 0)
      if (m.__tauriModule === 'Event') {
        if (m.message.cmd === 'listen') (listeners[m.message.event] ||= []).push(m.message.handler)
        return reply(1)
      }
      if (m.__tauriModule === 'Dialog') return reply(m.message.cmd === 'openDialog' ? '/w' : window.__mock.saveAs)
      if (m.__tauriModule) return reply(null)
      calls.push(m.cmd)
      if (m.cmd === 'open_file') return m.path in disk ? reply(disk[m.path]) : fail('no such file')
      if (m.cmd === 'save_file') { disk[m.path] = m.content; return reply(null) }
      if (m.cmd === 'file_stat') return reply({ exists: m.path in disk, mtime_ms: (disk[m.path] || '').length, len: (disk[m.path] || '').length })
      if (m.cmd === 'list_directory') return reply(list(m.path))
      if (m.cmd === 'check_syntax') return reply([])
      if (m.cmd === 'repl_run') return window.__mock.runs.push({ session: m.session, file: m.file, figures: m.figures, reply })
      if (m.cmd === 'repl_stop') { window.__mock.stops.push(m.session); return reply(true) }
      if (['close_guard_report', 'close_guard_ack', 'close_guard_confirm'].includes(m.cmd)) return reply(null)
      return fail('not available in the smoke test')
    }
  })
  const url = `http://localhost:${port}/`
  await work.goto(url, { waitUntil: 'load' })
  await work.waitForSelector('.monaco-editor', { timeout: 30000 })

  const step = async (label, fn) => {
    try { await fn(); workChecks++ } catch (e) { failures.push(`[work] ${label}: ${String(e.message || e).split('\n')[0]}`) }
  }
  const tab = (name) => work.locator(`[role=tab]:has-text("${name}")`).first()
  // Monaco paints on the next frames, so wait before reading what it shows.
  const text = async () => {
    await work.waitForTimeout(400)
    return work.evaluate(() => [...document.querySelectorAll('.monaco-editor .view-line')]
      .sort((a, b) => parseFloat(a.style.top) - parseFloat(b.style.top))
      .map((l) => l.textContent.replace(/\u00a0/g, ' ')).join('\n').trim())
  }
  const typeAtEnd = async (more) => {
    await work.locator('.monaco-editor .view-lines').first().click()
    await work.keyboard.press('Control+End')
    await work.keyboard.type(more)
  }
  const equal = (got, want, what) => { if (got !== want) throw new Error(`${what}: ${JSON.stringify(got)}, expected ${JSON.stringify(want)}`) }
  const dialog = work.locator('[role=alertdialog]')
  const choose = (value) => work.locator(`[data-choice="${value}"]`).click()
  // A row of the file tree, not the tab of the same name.
  const inTree = (name) => work.locator(':has(> .qu-file-heading)').getByText(name, { exact: true })

  await step('open a folder', async () => {
    await work.getByText('Files', { exact: true }).first().click()
    await work.getByText('Open Folder', { exact: false }).first().click()
    await inTree('alpha.qu').waitFor({ timeout: 5000 })
    await inTree('sub').click()
    await inTree('deep.qu').waitFor({ timeout: 5000 })
    await inTree('alpha.qu').click()
    await inTree('beta.qu').click()
  })
  await step('undo in one tab leaves the other tab alone', async () => {
    await work.waitForTimeout(300)
    await work.locator('.monaco-editor .view-lines').first().click()
    await work.keyboard.press('Control+z')
    equal(await text(), 'b = 2', 'beta after one undo')
    await typeAtEnd('x')
    await tab('alpha.qu').click()
    await typeAtEnd('y')
    await tab('beta.qu').click()
    await work.locator('.monaco-editor .view-lines').first().click()
    await work.keyboard.press('Control+z')
    equal(await text(), 'b = 2', 'beta after undo')
    await tab('alpha.qu').click()
    equal(await text(), 'a = 1\ny', 'alpha kept its edit')
  })
  await step('Ctrl+R asks first, and the reload can be undone', async () => {
    await work.keyboard.press('Control+r')
    await dialog.waitFor({ timeout: 3000 })
    await choose('cancel')
    equal(await text(), 'a = 1\ny', 'alpha after Cancel')
    await work.keyboard.press('Control+r')
    await choose('reload')
    await work.waitForTimeout(300)
    equal(await text(), 'a = 1', 'alpha after Reload')
    await work.locator('.monaco-editor .view-lines').first().click()
    await work.keyboard.press('Control+z')
    equal(await text(), 'a = 1\ny', 'alpha after undoing the reload')
  })
  await step('the caret stays where it was over a tab change, also with mixed line ends', async () => {
    const caret = () => work.evaluate(() => document.body.innerText.match(/Ln \d+, Col \d+/)?.[0])
    await inTree('mixed.qu').click()
    await work.waitForTimeout(300)
    await work.locator('.monaco-editor .view-lines').first().click()
    await work.keyboard.press('Control+Home')
    for (let i = 0; i < 4; i++) await work.keyboard.press('ArrowDown')
    await work.waitForTimeout(200)
    equal(await caret(), 'Ln 5, Col 1', 'caret before')
    await tab('alpha.qu').click()
    await work.waitForTimeout(300)
    await tab('mixed.qu').click()
    await work.waitForTimeout(300)
    equal(await caret(), 'Ln 5, Col 1', 'caret after')
    await tab('alpha.qu').click()
  })
  await step('a drawing and its source open side by side', async () => {
    await inTree('pic.svg').click()
    await work.getByText('View source', { exact: true }).click()
    await work.waitForSelector('.monaco-editor', { timeout: 5000 })
    await tab('(source)').waitFor({ timeout: 1000 })
    // Saving the source keeps both tabs, told apart by their names.
    await typeAtEnd(' ')
    await work.keyboard.press('Control+s')
    await work.waitForTimeout(300)
    equal(await work.locator('[role=tab]:has-text("pic.svg")').count(), 2, 'tabs of pic.svg after a save')
    await tab('(source)').waitFor({ timeout: 1000 })
    await work.keyboard.press('Control+w')
    await tab('pic.svg').click()
    await work.keyboard.press('Control+w')
    await tab('pic.svg').waitFor({ state: 'detached', timeout: 1000 })
    await tab('alpha.qu').click()
  })
  await step('closing a changed tab offers Save; Escape cancels', async () => {
    await work.locator('.monaco-editor .view-lines').first().click()
    await work.keyboard.press('Control+w')
    await dialog.waitFor({ timeout: 3000 })
    // The keyboard stays with the question...
    for (let i = 0; i < 4; i++) {
      await work.keyboard.press('Tab')
      if (!(await work.evaluate(() => !!document.activeElement?.closest('[role=alertdialog]')))) throw new Error('Tab left the question')
    }
    await work.keyboard.press('Escape')
    await dialog.waitFor({ state: 'detached', timeout: 3000 })
    await tab('alpha.qu').waitFor({ timeout: 1000 })
    // ...and goes back to the editor.
    await work.keyboard.press('Control+End')
    await work.keyboard.type('z')
    equal(await text(), 'a = 1\nyz', 'typing after Escape')
    await work.keyboard.press('Backspace')
    await work.keyboard.press('Control+w')
    await choose('save')
    await tab('alpha.qu').waitFor({ state: 'detached', timeout: 3000 })
    equal(await work.evaluate(() => window.__mock.disk['/w/alpha.qu']), 'a = 1\ny', 'alpha on disk')
  })
  await step('a new file saved into the folder appears in the tree', async () => {
    await work.evaluate(() => { window.__mock.saveAs = '/w/tree_new.qu' })
    await work.keyboard.press('Control+n')
    await work.waitForTimeout(300)
    await typeAtEnd('n = 1')
    await work.keyboard.press('Control+s')
    await inTree('tree_new.qu').waitFor({ timeout: 5000 })
    await inTree('deep.qu').waitFor({ timeout: 1000 })
  })
  await step('typing on after a save is not taken for a change by another program', async () => {
    await work.waitForTimeout(300)
    await typeAtEnd('2')
    await work.keyboard.press('Control+s')
    await work.waitForTimeout(300)
    await typeAtEnd('3')
    // What the disk watch runs on a timer while the window has the focus.
    await work.evaluate(() => window.dispatchEvent(new Event('focus')))
    await work.waitForTimeout(500)
    if (await work.getByText('Changed on disk', { exact: false }).count()) throw new Error('warned about its own save')
  })
  await step('a second window neither offers nor deletes the work of this one', async () => {
    await work.waitForTimeout(2000)
    const mine = () => work.evaluate(() => Object.entries(localStorage).filter(([k]) => k.startsWith('qu-studio.autosave')).map(([, v]) => v).join())
    const before = await mine()
    if (!before.includes('tree_new.qu')) throw new Error('no recovery record: ' + before)
    const second = await context.newPage()
    await second.goto(url, { waitUntil: 'load' })
    await second.waitForSelector('.monaco-editor', { timeout: 30000 })
    // Longer than the second look a running window's record gets.
    await second.waitForTimeout(4500)
    if (await second.locator('[role=alertdialog]').count()) throw new Error('offered live work')
    await second.close()
    equal(await mine(), before, 'recovery record')
  })
  await step('closing the window with unsaved tabs asks; a second request keeps asking', async () => {
    await typeAtEnd('1')
    await work.keyboard.press('Control+n')
    await work.waitForTimeout(300)
    await typeAtEnd('scratch = 7')
    await work.evaluate(() => { window.__mock.emit('qu-close-requested'); window.__mock.emit('qu-close-requested') })
    await dialog.waitFor({ timeout: 3000 })
    equal(await dialog.count(), 1, 'dialogs')
    await choose('cancel')
    if (await work.evaluate(() => window.__mock.calls.includes('close_guard_confirm'))) throw new Error('closed after Cancel')
  })
  await step('the recovery question survives being left unanswered', async () => {
    await work.waitForTimeout(2000)
    await work.reload({ waitUntil: 'load' })
    await dialog.waitFor({ timeout: 10000 })
    await work.waitForTimeout(2000)
    await work.reload({ waitUntil: 'load' })
    await dialog.waitFor({ timeout: 10000 })
    await work.keyboard.press('Escape')
    await choose('restore')
    await tab('tree_new.qu').waitFor({ timeout: 5000 })
    await tab('untitled').waitFor({ timeout: 5000 })
  })
  await step('restored tabs stay covered, and Discard at close forgets them', async () => {
    await work.waitForTimeout(2000)
    const records = () => work.evaluate(() => Object.entries(localStorage).filter(([k]) => k.startsWith('qu-studio.autosave')).map(([, v]) => JSON.parse(v)))
    const names = (await records()).flatMap((r) => r.tabs).map((t) => t.name).sort().join()
    // beta.qu was typed into and undone: still marked unsaved.
    equal(names, 'beta.qu,tree_new.qu,untitled-1.qu', 'recovery record')
    await work.evaluate(() => window.__mock.emit('qu-close-requested'))
    await choose('discard')
    await work.waitForTimeout(300)
    equal((await records()).length, 0, 'recovery records after Discard')
    if (!(await work.evaluate(() => window.__mock.calls.includes('close_guard_confirm')))) throw new Error('did not close')
  })
  await step('text typed with every tab closed gets a tab', async () => {
    await work.reload({ waitUntil: 'load' })
    await work.waitForSelector('.monaco-editor', { timeout: 30000 })
    await work.waitForTimeout(500)
    await work.keyboard.press('Control+w')
    await work.locator('.monaco-editor').first().click()
    await work.keyboard.type('kept = 1')
    await tab('untitled-1.qu').waitFor({ timeout: 2000 })
    equal(await text(), 'kept = 1', 'typed text')
    await work.keyboard.press('Control+w')
    await dialog.waitFor({ timeout: 3000 })
  })

  // Runs, with one interpreter per file.
  const mock = (fn, arg) => work.evaluate(fn, arg)
  await step('a page that loads ends the interpreters of the one before it', async () => {
    equal(await mock(() => window.__mock.calls.filter((c) => c === 'repl_page_started').length), 1, 'times told')
  })
  const runCount = () => mock(() => window.__mock.runs.length)
  const lastRun = () => mock(() => { const { reply, ...r } = window.__mock.runs.at(-1); return r })
  const figureCount = () => work.locator('.qu-figure-thumb').count()
  const figure = 'data:image/svg+xml;base64,' + Buffer.from('<svg xmlns="http://www.w3.org/2000/svg" width="9" height="9"/>').toString('base64')
  await step('a second Run during a run is refused, not started beside it', async () => {
    await work.keyboard.press('Escape')
    await dialog.waitFor({ state: 'detached', timeout: 3000 })
    await work.locator('select[aria-label="REPL session"]').selectOption('perFile')
    await work.locator('.monaco-editor .view-lines').first().click()
    await work.keyboard.press('Control+Enter')
    await work.waitForTimeout(200)
    await work.keyboard.press('Control+Enter')
    await work.keyboard.press('Alt+Enter')
    await work.getByText('A script is still running.').first().waitFor({ timeout: 2000 })
    equal(await runCount(), 1, 'runs started')
    await mock((f) => window.__mock.finishRun({ plots: [f] }), figure)
    await work.waitForTimeout(300)
    equal(await figureCount(), 1, 'figures after the run')
  })
  await step('saving an untitled script keeps its interpreter and its figures', async () => {
    const before = await lastRun()
    equal(before.file, 'untitled-1.qu', 'the name a trace would show')
    await mock(() => { window.__mock.saveAs = '/w/run.qu'; window.__mock.calls.length = 0 })
    await work.keyboard.press('Control+s')
    await tab('run.qu').waitFor({ timeout: 3000 })
    await work.waitForTimeout(300)
    equal(await figureCount(), 1, 'figures after the save')
    equal(await mock(() => window.__mock.calls.includes('repl_close')), false, 'interpreter ended')
    await work.locator('textarea[aria-label="Qu prompt"]').fill('kept')
    await work.keyboard.press('Enter')
    await work.waitForTimeout(200)
    const prompt = await lastRun()
    equal(prompt.session, before.session, 'session after the save')
    equal(prompt.file, null, 'a prompt line is not in the file')
    await mock((f) => window.__mock.finishRun({ plots: [f] }), figure)
    await work.waitForTimeout(200)
  })
  await step('Stop ends the running script, also from another tab', async () => {
    await work.locator('.monaco-editor .view-lines').first().click()
    await work.keyboard.press('Control+Enter')
    await work.waitForTimeout(200)
    const running = await lastRun()
    await work.keyboard.press('Control+n')
    await tab('untitled').waitFor({ timeout: 2000 })
    await work.getByRole('button', { name: 'Stop', exact: true }).first().click()
    await work.waitForTimeout(200)
    equal((await mock(() => window.__mock.stops)).join(), running.session, 'session stopped')
    await mock(() => window.__mock.finishRun({ success: false, ended: true, error: 'Stopped. The interpreter was ended.' }))
    await work.getByText('Stopped. The interpreter was ended.').first().waitFor({ timeout: 2000 })
  })
  await step('a short report prints on one sheet', async () => {
    await mock(() => { window.print = () => { window.__printed = true } })
    await work.locator('.monaco-editor .view-lines').first().click()
    await work.keyboard.type('a = 1')
    await work.keyboard.press('Control+Enter')
    await work.waitForTimeout(200)
    const html = '<html><head><style>body { margin: 2rem auto; padding: 0 1rem 3rem; }</style></head><body><h1>Short</h1></body></html>'
    await mock((h) => window.__mock.finishRun({ reports: [h], report_paths: ['/w/short.html'] }), html)
    await work.getByRole('button', { name: 'Print', exact: true }).click()
    await work.waitForFunction(() => window.__printed, null, { timeout: 5000 })
    const sheets = (await work.pdf()).toString('latin1').match(/\/Type\s*\/Page\b/g) ?? []
    equal(sheets.length, 1, 'sheets')
  })
  await context.close()
}

await browser.close()
server.close()

if (!mounted) failures.unshift('the app did not mount: #root is empty')
if (failures.length) {
  console.error('Studio smoke render FAILED:\n' + failures.join('\n---\n'))
  process.exit(1)
}
console.log(`Studio smoke render: mounted, ${TABS.length} tabs opened, ${viewerChecks} viewer/drop checks passed, ${workChecks} unsaved-work and run checks passed, no unexpected errors`)
