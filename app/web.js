// 网页版的后台：没有 exe，片子由浏览器直接读，意见存在浏览器里（IndexedDB），什么都不往外传。node web.cjs 把它和 index.html 拼成一个网页
// 接口和 srv.rs 一样，界面不用管自己在哪边跑。renew 和 srv.rs 里的同名函数必须是一个规矩，test/web.cjs 会拿两边对着查
window.WEB = (() => {
  const kind = n => /\.(mp4|m4v|mov)$/i.test(n) ? 'video/mp4' : /\.(webm|mkv)$/i.test(n) ? 'video/webm' : '', ver = f => `${f.size}-${Math.round(f.lastModified)}`;
  const memo = (k, v) => { try { if (v === undefined) return localStorage.getItem('review-' + k); localStorage.setItem('review-' + k, v); } catch {} }, root = document.documentElement;
  root.lang = memo('lang') === 'zh' ? 'zh-CN' : 'en'; root.classList.toggle('light', memo('look') === 'light');

  // ---- 存意见：films 是意见和看到哪里，files 记着是哪个文件，pics 是截图 ----
  let db = null; const base = () => db ||= new Promise((ok, no) => {
    const r = indexedDB.open('review', 1); r.onupgradeneeded = () => { r.result.createObjectStore('films', { keyPath: 'id' }); r.result.createObjectStore('files', { keyPath: 'id' }); r.result.createObjectStore('pics'); };
    r.onsuccess = () => { r.result.onclose = () => { db = null; }; r.result.onversionchange = () => { r.result.close(); db = null; }; ok(r.result); }; r.onerror = () => no(r.error);
  }).catch(() => { db = null; throw Error('存不了'); });
  const tx = async f => { const d = await base(); return new Promise((ok, no) => { const t = d.transaction(['films', 'files', 'pics'], 'readwrite'), s = n => t.objectStore(n); let out; t.oncomplete = () => ok(out); t.onabort = () => no(t.error || Error('abort')); f(s('films'), s('files'), s('pics'), x => { out = x; }); }); };
  const edit = (id, f) => tx((films, _, __, done) => { films.get(id).onsuccess = e => { const d = e.target.result || { id }; done(f(d)); films.put(d); }; });       // 读、改、写在一次里做完，几个网页同时开也不会互相盖掉
  const change = (id, f) => edit(id, d => { const was = d.rev || 0; d.notes = f(d.notes || []); d.rev = was + 1; return { rev: was + 1, was }; });
  const each = (pics, id, f) => { pics.openCursor(IDBKeyRange.bound([id], [id, []])).onsuccess = e => { const c = e.target.result; if (c) { f(c.key[1], c); c.continue(); } }; }, shots = new Map();

  // ---- 片子：网页看不到文件在哪个文件夹，只有名字。Chrome 和 Edge 会给一个「把手」，AI 覆盖了文件，凭它能读到新的 ----
  const got = new Map(), urls = new Map(); let turn = 0;
  const keep = L => { const n = ++turn; if (L.length && !/Firefox/.test(navigator.userAgent)) navigator.storage?.persist?.().catch(() => {}); return L.map(x => { const k = n + '/' + x.name; got.set(k, x); return k; }); };       // 请浏览器别自己清掉意见；火狐会弹窗问，就算了
  const read = async k => { const x = got.get(k); if (!x) throw Error('没有这个文件'); return x.handle ? x.handle.getFile() : x.file; };
  const copy = async f => { if (!/^Win/.test(navigator.platform) || f.size > 1 << 30) return f; const L = [], N = 1 << 25; for (let a = 0; a < f.size; a += N) L.push(new Blob([await f.slice(a, a + N).arrayBuffer()])); return new Blob(L); };       // Windows 上播放器会一直占着文件，AI 盖不上去：先抄一份到浏览器里，原片马上放手。1 GB 以上的不抄
  const only = L => { for (const [u] of urls) if (!L.includes(u)) { URL.revokeObjectURL(u); urls.delete(u); } for (const x of got.values()) if (!L.includes(x.url)) x.url = ''; };       // 换片子、换新版以后，旧的那份还回去
  async function open(ks) {
    if (!ks.length) throw Error('空文件夹'); if (ks.some(k => !kind(k))) throw Error('不是视频');
    const files = await Promise.all(ks.map(async k => { const x = got.get(k), f = await read(k); if (x.url && ver(f) === x.ver) return { name: x.name, path: x.name, ver: x.ver, src: x.url }; const b = await copy(f), src = URL.createObjectURL(b.slice(0, b.size, kind(x.name))); urls.set(src, b); x.ver = ver(f); x.url = src; return { name: x.name, path: x.name, ver: x.ver, src }; }));
    const h = got.get(ks[0]).handle || null, key = files.map(f => f.name).join('|').toLowerCase(), same = (await tx((_, L, __, done) => { L.getAll().onsuccess = e => done(e.target.result); })).filter(x => x.key === key); let id = '';
    for (const x of same) if (!h || !x.handle || await x.handle.isSameEntry(h).catch(() => false)) { id = x.id; break; }       // 名字一样还得是同一个文件，两个文件夹里都叫 final.mp4 不会混。没有把手的浏览器只能认名字
    id ||= key + (same.length ? '~' + (same.length + 1) : ''); await tx((_, L) => { L.put({ id, key, handle: h }); }).catch(() => tx((_, L) => { L.put({ id, key, handle: null }); }));
    await tx((films, _, pics) => { films.get(id).onsuccess = e => { const L = new Set((e.target.result?.notes || []).map(n => n.id)); each(pics, id, (n, c) => { if (!L.has(n)) c.delete(); }); }; });       // 删掉的意见，截图留到下次打开才扔，中间还能找回
    return { id, name: files[0].name.replace(/\.[^.]+$/, '') + (files.length > 1 ? ` +${files.length - 1}` : ''), ps: ks, sig: files.map(f => f.name + ':' + f.ver).join('|'), files };
  }
  function renew(d, files) {
    const had = d.names || [], find = n => { let i = files.findIndex(x => x.name === n.f && x.ver === n.ver); if (i < 0) i = files.findIndex(x => x.ver === n.ver); if (i < 0) i = files.findIndex(x => x.name === n.f); if (i < 0 && had.length === files.length) { const k = had.indexOf(n.f); if (k >= 0 && !had.includes(files[k].name)) i = k; } return i; };
    const all = (d.notes || []).map(n => [n, find(n)]), held = all.some(([n]) => n.sent && !n.old), last = f => { const t = Number(f.ver.split('-').pop()); return isNaN(t) ? Infinity : t; };
    const took = ([n, i]) => !held && !n.old && i >= 0 && n.ver !== files[i].ver && (n.at || parseInt(n.id.slice(0, 8), 36) || 0) < last(files[i]), batch = all.filter(took).map(x => x[1]);
    const nos = all.filter(([n]) => !n.old).sort(([a, i], [b, j]) => (i < 0 ? 1e9 : i) - (j < 0 ? 1e9 : j) || a.t - b.t).map(([n]) => n.id), l = [];
    for (const x of all) {
      const [n, i] = x, mine = took(x), f = files[i];
      if (f && (n.ver !== f.ver || n.f !== f.name)) { if (n.old && (n.done || batch.includes(i))) continue; if (mine) n.no = nos.indexOf(n.id) + 1; if (mine || n.sent) n.old = 1; n.ver = f.ver; n.f = f.name; }
      l.push(n);
    }
    d.notes = l; d.names = files.map(f => f.name);
  }
  const pick = async () => {
    if (window.showOpenFilePicker) try { return keep((await showOpenFilePicker({ multiple: true, types: [{ accept: { 'video/*': ['.mp4', '.mov', '.m4v', '.webm', '.mkv'] } }] })).map(h => ({ name: h.name, handle: h }))); } catch (e) { if (e.name === 'AbortError') return []; }
    return new Promise(ok => { const i = Object.assign(document.createElement('input'), { type: 'file', multiple: true, accept: '.mp4,.mov,.m4v,.webm,.mkv', hidden: true }), end = L => { i.remove(); ok(L); }; i.onchange = () => end(keep([...i.files].map(f => ({ name: f.name, file: f })))); i.oncancel = () => end([]); document.body.append(i); i.click(); });
  };
  async function drop(e) {                // 拖进来的：文件、几个文件，Chrome 和 Edge 里还可以是一个文件夹
    const L = [...e.dataTransfer.items].filter(x => x.kind === 'file').map(x => [x.getAsFile(), x.getAsFileSystemHandle?.().catch(() => null)]), out = [];
    for (const [f, p] of L) { const h = await p; if (h?.kind === 'directory') { for await (const c of h.values()) if (c.kind === 'file' && kind(c.name) && !c.name.startsWith('._')) out.push({ name: c.name, handle: c }); } else if (h) out.push({ name: h.name, handle: h }); else if (f) out.push({ name: f.name, file: f }); }
    return keep(out);
  }
  function save(s) { const d = new Date(), p = n => String(n).padStart(2, '0'), a = Object.assign(document.createElement('a'), { href: URL.createObjectURL(new Blob(['\ufeff', s], { type: 'text/markdown' })), download: `revision-notes-${d.getFullYear()}${p(d.getMonth() + 1)}${p(d.getDate())}-${p(d.getHours())}${p(d.getMinutes())}${p(d.getSeconds())}.md` }); document.body.append(a); a.click(); a.remove(); setTimeout(() => URL.revokeObjectURL(a.href), 60000); return {}; }

  async function api(at, body) {
    const [p, s] = at.split('?'), q = new URLSearchParams(s), id = q.get('id'), v = typeof body === 'string' && /^[[{]/.test(body) && p !== 'md' ? JSON.parse(body) : body;
    switch (p) {
      case 'open': return open(q.getAll('p'));
      case 'ver': { const sig = (await Promise.all(q.getAll('p').map(async k => got.get(k)?.name + ':' + ver(await read(k))))).join('|'); return { sig, rev: await tx((films, _, __, done) => { films.get(id).onsuccess = e => done(e.target.result?.rev || 0); }), app: 1 }; }
      case 'take': return tx((films, _, pics, done) => { films.get(id).onsuccess = e => { const d = e.target.result || { id }, was = JSON.stringify(d.notes || []); if (!q.get('peek')) renew(d, v); if (JSON.stringify(d.notes) !== was) d.rev = (d.rev || 0) + 1; films.put(d); each(pics, id, (n, c) => shots.set(id + '/' + n, c.value)); done({ ...d, rev: d.rev || 0 }); }; });
      case 'note': return change(id, l => { const o = l.find(x => x.id === v.id); if (o) Object.assign(o, v); else l.push(v); return l; });
      case 'drop': return change(id, l => l.filter(x => x.id !== q.get('n')));
      case 'sent': return change(id, l => { for (const n of l) { const i = v.indexOf(n.id); if (i >= 0) { n.sent = 1; n.no = i + 1; } else if (n.old) n.done = 1; } return l; });
      case 'state': await edit(id, d => { Object.assign(d, v); }); return {};
      case 'pic': shots.set(id + '/' + q.get('n'), body); await tx((_, __, pics) => { pics.put(body, [id, q.get('n')]); }); return {};
      case 'copy': return { dir: '' };    // 网页不能往文件夹里放截图，位置靠时间和坐标说清
      case 'md': return save(body);
      case 'pick': return pick();
      case 'lang': case 'look': memo(p, q.get('v')); return {};
      default: return {};
    }
  }
  return { api, drop, renew, only, pic: (id, n) => shots.get(id + '/' + n) || '', live: ks => ks.every(k => got.get(k)?.handle), bytes: async (src, a, z) => { const f = urls.get(src); return [await f.slice(a, z).arrayBuffer(), f.size]; } };
})();
