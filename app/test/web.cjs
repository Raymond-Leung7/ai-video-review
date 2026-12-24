// 网页版自检：node test/web.cjs [截图目录] [只跑哪个浏览器]。像双击下载来的网页那样从硬盘上打开 docs/index.html，把真文件拖进去；测试片是 run.cjs 造的那些。
// Chrome 必须过；Firefox 和 WebKit（Safari 的内核）装了 playwright 自带的才查，没装就跳过。Windows 上的 WebKit 放不了视频，只查意见存不存得住，所以 Safari 里放片子、拖时间轴这些，自检管不到
const pw = require('./playwright.cjs'), { spawn } = require('child_process'), { pathToFileURL } = require('url'), fs = require('fs'), path = require('path'), os = require('os');
const HERE = path.join(__dirname, '..'), CLIPS = path.join(os.tmpdir(), 'review-clips'), TMP = fs.mkdtempSync(path.join(os.tmpdir(), 'review-web-')), OUT = process.argv[2] || path.join(TMP, 'shots'), EXE = process.env.REVIEW_EXE || path.join(HERE, '..', 'Review.exe'), PORT = 4694, PAGE = pathToFileURL(path.join(HERE, '../docs/index.html')).href;
let bad = 0, count = 0; const ok = (n, c, x) => { count++; if (!c) bad++; if (!c || process.env.ALL) console.log((c ? 'PASS ' : 'FAIL ') + n + (x === undefined ? '' : '  ' + JSON.stringify(x))); };
const place = (dir, name, c) => { const d = path.join(TMP, dir), f = path.join(d, name); fs.mkdirSync(d, { recursive: true }); fs.copyFileSync(path.join(CLIPS, c), f); const t = new Date(Date.now() - 60000); fs.utimesSync(f, t, t); return f; };
const swap = (f, c) => { fs.copyFileSync(path.join(CLIPS, c), f + '.new'); const t = new Date(); fs.utimesSync(f + '.new', t, t); for (let i = 0; ; i++) try { return fs.renameSync(f + '.new', f); } catch (e) { if (i > 40) throw e; Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 25); } };
fs.mkdirSync(OUT, { recursive: true });

async function page(cx, zh = true) {
  const g = await cx.newPage(); g.errs = []; g.asked = []; g.on('pageerror', e => g.errs.push(e.message)); g.on('console', m => m.type() === 'error' && g.errs.push(m.text())); g.on('request', r => { if (!/^(file|blob|data):/.test(r.url())) g.asked.push(r.url()); });
  await g.addInitScript(zh => { if (zh && !localStorage.getItem('review-lang')) localStorage.setItem('review-lang', 'zh'); const no = async s => { window.copied = s; }; try { navigator.clipboard.writeText = no; } catch {} if (window.noPicker !== false) delete window.showOpenFilePicker; }, zh);
  g.w = ms => g.waitForTimeout(ms); g.up = () => g.waitForFunction(() => film && v() && v().readyState >= 2 && !v().seeking, null, { timeout: 15000 }).catch(async () => { throw Error('片子没出来 ' + JSON.stringify(await g.evaluate(() => [$('#toast').textContent, film && film.name]))); });
  g.load = async () => { await g.goto(PAGE); await g.waitForFunction(() => window.WEB && document.querySelector('#start b').textContent); }; await g.load();
  const fresh = async f => { await g.evaluate(() => { window.was = film; }); await f(); await g.waitForFunction(() => film !== was, null, { timeout: 15000 }).catch(() => {}); await g.up(); };
  g.drag = (...files) => fresh(async () => { const c = g.cdp ||= await cx.newCDPSession(g), d = { items: [], files, dragOperationsMask: 1 }; for (const type of ['dragEnter', 'dragOver', 'drop']) await c.send('Input.dispatchDragEvent', { type, x: 300, y: 300, data: d }); });
  g.pick = (...files) => fresh(async () => { const [c] = await Promise.all([g.waitForEvent('filechooser'), g.click('#open')]); await c.setFiles(files); });
  g.at = async (x, y) => { const c = await g.locator('#stage').boundingBox(); return [c.x + c.width * x, c.y + c.height * y]; };
  g.st = () => g.evaluate(() => ({ title: film && film.name, segs: S.length, playing: playing(), toast: $('#toast').textContent, notes: notes.map(n => ({ text: n.text, r: !!n.r, t: n.t, old: !!n.old, sent: !!n.sent, pic: (n.pic || '').slice(0, 22) })) }));
  g.say = async (t, s) => { await g.evaluate(t => { $('#big').hidden = true; seek(t); }, t); await g.up(); await g.evaluate(() => { if (playing()) pause(); else rest(); }); await g.keyboard.type(s); await g.keyboard.press('Enter'); await g.w(150); await g.evaluate(() => pause()); };
  g.fine = n => { ok(n + '：没有报错', !g.errs.length, g.errs.slice(0, 2)); ok(n + '：什么都没往外连', !g.asked.length, g.asked.slice(0, 2)); }; return g;
}
const until = async (f, ms = 12000) => { const t = Date.now(); for (;;) { if (await f()) return true; if (Date.now() - t > ms) return false; await new Promise(r => setTimeout(r, 150)); } };

// renew 有两份（srv.rs 和 web.js），随机造几百种情形，两边算出来必须一样
async function twin(g) {
  const data = path.join(TMP, 'data'); fs.mkdirSync(data); const p = spawn(EXE, ['--serve'], { env: { ...process.env, REVIEW_PORT: PORT, REVIEW_DATA: data, REVIEW_TEST: '1' }, stdio: 'ignore' }), call = (at, b) => fetch(`http://127.0.0.1:${PORT}/api/${at}`, { headers: { 'sec-fetch-site': 'same-origin' }, ...(b === undefined ? {} : { method: 'POST', body: JSON.stringify(b) }) }).then(r => r.json());
  try {
    if (!await until(() => call('ping').then(() => true, () => false), 5000)) return ok('后台起得来', false);
    let seed = 7; const rnd = n => (seed = (seed * 1103515245 + 12345) % 2147483648) % n, T0 = 1760000000000, name = () => 'abcd'[rnd(4)] + '.mp4', pin = () => `${100 + rnd(3)}-${T0 + rnd(4) * 1000}`, cases = [];
    for (let k = 0; k < 300; k++) { const some = () => { const L = []; for (let i = 0; i <= rnd(3); i++) { const n = name(); if (!L.some(x => x.name === n)) L.push({ name: n, ver: pin() }); } return L; };
      cases.push({ first: some(), notes: Array.from({ length: rnd(6) }, (_, i) => ({ id: (T0 + rnd(5) * 1000 - 500).toString(36) + 'n' + i, f: name(), ver: pin(), t: rnd(20), text: 'x' + i, ...(rnd(3) ? {} : { sent: 1 }), ...(rnd(3) ? {} : { old: 1 }), ...(rnd(4) ? {} : { done: 1 }), ...(rnd(3) ? {} : { at: T0 + rnd(5) * 1000 - 500 }) })), next: [some(), some()] }); }
    const rust = []; for (let k = 0; k < cases.length; k += 30) rust.push(...await Promise.all(cases.slice(k, k + 30).map(async (c, i) => { const id = 'f' + (k + i); await call('take?id=' + id, c.first); for (const n of c.notes) await call('note?id=' + id, n); const out = []; for (const f of c.next) out.push((await call('take?id=' + id, f)).notes); return out; })));
    const js = await g.evaluate(L => L.map(c => { const d = { notes: [] }; WEB.renew(d, c.first); d.notes = structuredClone(c.notes); return c.next.map(f => { WEB.renew(d, f); return structuredClone(d.notes); }); }), cases);
    const flat = L => JSON.stringify(L.map(l => l.map(n => Object.entries(n).sort(([a], [b]) => a < b ? -1 : 1)))), off = cases.findIndex((_, i) => flat(rust[i]) !== flat(js[i])); ok('换新版时意见怎么变，网页版和 exe 算得一样', off < 0, off < 0 ? undefined : [cases[off], rust[off], js[off]]); ok('这些情形里真有变灰的', rust.flat(2).filter(n => n.old).length > 100);
  } finally { p.kill(); }
}

// 几个网页一起开、连着刷新、截图失败，话都不能丢
async function safe(b) {
  const cx = await b.newContext({ viewport: { width: 1280, height: 800 } }), a = place('不丢', '不丢.mp4', 'f30.mp4'), p = await page(cx), q = await page(cx); let s; await p.drag(a);
  await p.evaluate(() => rest()); await p.keyboard.type('甲没按回车'); await p.w(100); await p.goto('about:blank'); await q.goto('about:blank'); await q.goto(PAGE); await q.goto(PAGE); await q.waitForFunction(() => window.WEB && document.querySelector('#start b').textContent); await q.drag(a); await until(async () => (await q.st()).notes.length); s = await q.st(); ok('两个网页先后关、又连着刷新两次，打到一半的还在', s.notes.length === 1 && s.notes[0].text === '甲没按回车', s.notes);
  await q.evaluate(() => { HTMLCanvasElement.prototype.toDataURL = () => { throw new DOMException('tainted', 'SecurityError'); }; }); await q.say(4, '截不了图也要记下'); s = await q.st(); ok('浏览器不让截图，话照样存', s.notes.some(n => n.text === '截不了图也要记下'), s.notes); q.errs = q.errs.filter(x => !/'localStorage' property|'beforeunload'/.test(x)); q.fine('不丢'); await cx.close();       // 空白页读不了 localStorage、没点过就不弹「确定离开」，都是浏览器自己的规矩
}
const only = process.argv[3], took = {};
async function chrome() {
  const b = await pw.chromium.launch({ channel: 'chrome', headless: true, args: ['--mute-audio'] });
  try {
    const cx = await b.newContext({ viewport: { width: 1280, height: 800 }, acceptDownloads: true }), a = place('甲', 'final.mp4', 'big.mp4'); let g = await page(cx), s;
    ok('空着打开，说的是中文', await g.evaluate(() => $('#start b').textContent) === '把片子拖到这里'); await g.screenshot({ path: OUT + '/web_start.png' });
    await g.drag(a); s = await g.st(); ok('拖进来就打开，不自动播放', s.title === 'final' && !s.playing, s); ok('认得出是能自己更新的', await g.evaluate(() => WEB.live(film.ps)));
    await until(() => g.evaluate(() => !!S[0].ix)); ok('拖动时直接解原片', await g.evaluate(() => !!S[0].ix?.cfg)); const tl = await g.locator('#tl').boundingBox(); await g.mouse.move(tl.x + 200, tl.y + 50); await g.mouse.down(); await g.mouse.move(tl.x + 600, tl.y + 50, { steps: 12 }); await g.w(500); ok('拖着时画面跟得上', await g.evaluate(() => !cover.hidden && ghost && Math.abs(reel.shown - reel.T) <= 1), await g.evaluate(() => [cover.hidden, reel.shown, reel.T, reel.bad])); await g.mouse.up(); await g.w(400);
    await g.evaluate(() => { $('#big').hidden = true; seek(10); }); await g.up(); await g.mouse.click(...await g.at(.3, .4)); await g.w(100); await g.keyboard.type('字太小'); await g.keyboard.press('Enter'); await g.w(200); await g.evaluate(() => pause()); await g.say(20, '音乐太吵'); s = await g.st(); ok('点画面和直接打字都能提', s.notes.length === 2 && s.notes[0].r && !s.notes[1].r, s.notes); ok('有截图', s.notes.every(n => n.pic.startsWith('data:image/jpeg')), s.notes); await g.screenshot({ path: OUT + '/web_notes.png' });
    ok('复制的话里写明是网页版', await g.evaluate(async () => { $('#go').click(); await new Promise(r => setTimeout(r, 300)); return copied; }).then(t => t.includes('文件：final.mp4') && t.includes('网页版') && t.includes('自己换成新的') && !t.includes('截图：')));
    const [d] = await Promise.all([g.waitForEvent('download'), g.click('#md')]), md = fs.readFileSync(await d.path(), 'utf8'); ok('导出一个 MD 文件', /^revision-notes-\d{8}-\d{6}\.md$/.test(d.suggestedFilename()) && md.startsWith('\ufeff# 修改意见：final') && md.includes('字太小') && md.includes('点 (384, 288)'), md.slice(0, 200));
    await g.keyboard.type('没按回车'); await g.w(100); await g.load(); await g.drag(a); s = await g.st(); ok('重开网页再拖进来，意见都在，打到一半的也在', s.notes.length === 3 && s.notes.some(n => n.text === '没按回车') && s.notes.every(n => n.pic), s.notes); g.fine('重开');
    swap(a, 'bf.mp4'); ok('AI 覆盖了文件，自己换成新版', await until(async () => (await g.st()).notes.filter(n => n.old).length === 2), await g.st()); s = await g.st(); ok('发过的变灰，没发过的不动', s.notes.find(n => n.text === '没按回车').old === false && /片子更新了/.test(s.toast), s); await g.screenshot({ path: OUT + '/web_new.png' });
    await g.evaluate(() => { const n = notes.find(n => !n.old); drop(n); gone.push(n); render(); }); await g.keyboard.press('Meta+z'); await g.w(200); ok('苹果键加 Z 也能找回', (await g.st()).notes.length === 3);
    const c = place('乙', 'final.mp4', 'big.mp4'); await g.drag(c); s = await g.st(); ok('别的文件夹里同名的片子，意见不混', s.notes.length === 0, s.notes); await g.say(5, '乙的'); await g.drag(a); s = await g.st(); ok('换回来还是原来那些', s.notes.length === 3, s.notes);
    const two = [place('分段', '10.mp4', '30.mp4'), place('分段', '2.mp4', 'f30.mp4')]; await g.drag(...two); s = await g.st(); ok('一次拖几段进来合成一部，2 排在 10 前面', s.segs === 2 && await g.evaluate(() => film.files[0].name) === '2.mp4', s); await g.say(await g.evaluate(() => S[1].start + 2), '第二段的'); ok('几段的写明是第几段', await g.evaluate(async () => { $('#go').click(); await new Promise(r => setTimeout(r, 300)); return copied; }).then(t => t.includes('第 2 段 10.mp4 0:02')));
    // 自检的工具拖不了文件夹，拿一个冒充的
    await g.evaluate(() => { document.body.insertAdjacentHTML('beforeend', '<input type="file" id="fake" multiple>'); }); await g.setInputFiles('#fake', two); await g.evaluate(async () => { const L = [...$('#fake').files].map(f => ({ kind: 'file', name: f.name, getFile: async () => f, isSameEntry: async () => false })); window.was = film; take(await web.drop({ dataTransfer: { items: [{ kind: 'file', getAsFile: () => null, getAsFileSystemHandle: async () => ({ kind: 'directory', values: async function* () { yield* L; yield { kind: 'file', name: 'x.txt' }; } }) }] } })); }); await g.waitForFunction(() => film !== was); await g.up(); s = await g.st(); ok('拖一个文件夹也行，别的文件不管', s.segs === 2 && !s.notes.length, s);
    ok('网页自己连不出去', await g.evaluate(() => fetch('https://example.com/').then(() => false, () => true))); g.errs = g.errs.filter(x => !/example\.com|Failed to load resource|Fetch API/.test(x)); g.asked = g.asked.filter(x => !/example\.com/.test(x)); g.fine('Chrome'); await twin(g); await safe(b);
    ok('苹果电脑留下的 ._ 小文件不算片子', await g.evaluate(async () => { const h = n => ({ kind: 'file', name: n }); return (await web.drop({ dataTransfer: { items: [{ kind: 'file', getAsFile: () => null, getAsFileSystemHandle: async () => ({ kind: 'directory', values: async function* () { yield h('._1.mp4'); yield h('1.mp4'); } }) }] } })).length; }) === 1);
    ok('读不到文件了会说一声', await g.evaluate(async () => { const was = web.api; web.api = async (p, x) => { if (p.startsWith('ver')) throw new DOMException('x', 'NotAllowedError'); return was(p, x); }; await check(); await check(); web.api = was; return $('#toast').textContent; }).then(t => t.includes('重新打开一次片子')));
    const e = await page(await b.newContext({ viewport: { width: 1280, height: 800 } }), false); ok('没选过语言就是英文', await e.evaluate(() => $('#start b').textContent) === 'Drop a video here'); await e.click('#lang'); await e.click('#sun'); await e.load(); ok('语言和日夜记得住', await e.evaluate(() => $('#open').textContent.trim() === '打开片子' && document.documentElement.classList.contains('light')));
  } finally { await b.close(); }
}
async function other(name) {              // 没有把手的浏览器：点「打开片子」选文件；换了新版要重新打开一次
  let b; try { b = await pw[name].launch({ headless: true }); } catch { return console.log(`${name} 没装，跳过`); }
  try {
    const cx = await b.newContext({ viewport: { width: 1280, height: 800 } }), f = place(name, 'cut.mp4', 'f30.mp4'); let g = await page(cx), s; const plays = await g.evaluate(() => document.createElement('video').canPlayType('video/mp4; codecs="avc1.64001f"')), src = plays ? 'f30.mp4' : 'w.webm', next = plays ? '30.mp4' : 'w.webm', file = plays ? f : place(name, 'cut.webm', 'w.webm');
    await g.pick(file); s = await g.st(); ok(name + '：选了就打开', s.title === 'cut', s); await g.say(3, '第一条'); await g.mouse.click(...await g.at(.5, .5)); await g.w(100); await g.keyboard.type('第二条'); await g.keyboard.press('Enter'); await g.w(200); await g.evaluate(() => pause()); s = await g.st(); ok(name + '：能提意见，有截图', s.notes.length === 2 && s.notes.every(n => n.pic.startsWith('data:image/jpeg')), s.notes);
    ok(name + '：复制的话里不说会自己更新', await g.evaluate(async () => { $('#go').click(); await new Promise(r => setTimeout(r, 300)); return window.copied || ''; }).then(t => !t || (t.includes('第一条') && !t.includes('自己换成新的'))));
    const tl = await g.locator('#tl').boundingBox(); await g.mouse.move(tl.x + 100, tl.y + 50); await g.mouse.down(); await g.mouse.move(tl.x + 500, tl.y + 50, { steps: 10 }); await g.w(400); await g.mouse.up(); await g.up(); ok(name + '：拖时间轴到得了', Math.abs(await g.evaluate(() => now() / TOTAL) - 500 / tl.width) < .03, await g.evaluate(() => [now(), TOTAL, S[0].ix && !!S[0].ix.cfg]));
    await g.screenshot({ path: `${OUT}/web_${name}.png` }); await g.load(); await g.pick(file); s = await g.st(); ok(name + '：重开网页意见还在', s.notes.length === 2 && s.notes.every(n => n.pic), s.notes); await g.w(300);
    fs.copyFileSync(path.join(CLIPS, next), file); await g.w(300); await g.pick(file); s = await g.st(); ok(name + '：重新打开新版，发过的变灰', s.notes.length === 2 && s.notes.every(n => n.old), s.notes); g.errs = g.errs.filter(x => !/WebKitBlobResource|blob:/.test(x)); g.fine(name + ` (${src})`);
    if (plays) { const o = await page(cx); fs.copyFileSync(path.join(CLIPS, 'f30.mp4'), file); await g.w(300); await o.pick(file); await o.say(5, '新版上说的'); await o.evaluate(async () => { $('#go').click(); await new Promise(r => setTimeout(r, 300)); }); await o.w(7000); s = await o.st(); ok(name + '：旧网页还开着，新版上说的不会自己变灰', s.notes.some(n => n.text === '新版上说的' && !n.old), s.notes); }
  } finally { await b.close(); }
}
async function webkit() {
  let b; try { b = await pw.webkit.launch({ headless: true }); } catch { return console.log('webkit 没装，跳过'); }
  try {
    const cx = await b.newContext(), g = await page(cx), f = place('webkit', 'cut.mp4', 'f30.mp4'), get = async () => { await g.evaluate(() => { document.body.insertAdjacentHTML('beforeend', '<input type="file" id="fake">'); }); await g.setInputFiles('#fake', f); return g.evaluate(async () => { const [k] = await web.drop({ dataTransfer: { items: [{ kind: 'file', getAsFile: () => $('#fake').files[0] }] } }), o = await web.api('open?p=' + enc(k)); window.id = o.id; window.fs = o.files.map(({ name, ver }) => ({ name, ver })); const d = await web.api('take?id=' + enc(id), fs); return d.notes.map(n => ({ ...n, pic: web.pic(id, n.id) })); }); };
    ok('webkit：第一次打开是空的', (await get()).length === 0); await g.evaluate(async () => { await web.api('note?id=' + enc(id), JSON.stringify({ id: 'mjxxxxxx1', f: fs[0].name, ver: fs[0].ver, t: 1, text: '一' })); await web.api('pic?n=mjxxxxxx1&id=' + enc(id), 'data:image/jpeg;base64,AA'); await web.api('note?id=' + enc(id), JSON.stringify({ id: 'mjxxxxxx2', f: fs[0].name, ver: fs[0].ver, t: 2, text: '二' })); await web.api('drop?n=mjxxxxxx2&id=' + enc(id), ''); });
    await g.load(); const L = await get(); ok('webkit：关了再开，意见和截图还在，删掉的没回来', L.length === 1 && L[0].text === '一' && L[0].pic.endsWith('AA'), L); g.fine('webkit');
  } finally { await b.close(); }
}
(async () => {
  const t0 = Date.now(), all = { chrome, firefox: () => other('firefox'), webkit }; await Promise.all(Object.keys(all).filter(n => !only || n === only).map(n => all[n]().catch(e => { bad++; console.log('FAIL ' + n + '  ' + e.message); }).then(() => { took[n] = Math.round((Date.now() - t0) / 1000); })));
  for (let i = 0; i < 10; i++) try { fs.rmSync(process.argv[2] ? TMP : path.join(TMP, 'data'), { recursive: true, force: true }); break; } catch { await new Promise(r => setTimeout(r, 200)); }
  console.log(`网页版：${count} 项，${bad} 项没过，用了几秒 ${JSON.stringify(took)}，截图在 ${OUT}`); process.exit(bad ? 1 : 0);
})();
