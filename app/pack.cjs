// 做三个下载包：node pack.cjs。先跑过 build.cjs。结果在 dist\：便携包、安装版、网页版，还有校验值，都是传到 Releases 用的
const { spawnSync } = require('child_process'), { createHash } = require('crypto'), fs = require('fs'), path = require('path'), ROOT = path.join(__dirname, '..'), DIST = path.join(ROOT, 'dist'), TMP = path.join(DIST, 'tmp'), EXE = path.join(ROOT, 'Review.exe');
const V = fs.readFileSync(path.join(__dirname, 'Cargo.toml'), 'utf8').match(/^version = "(.+)"/m)[1], die = s => { console.log(s); process.exit(1); }, run = (cmd, args) => { const r = spawnSync(cmd, args, { stdio: 'inherit', windowsHide: true }); if (r.status !== 0) die('没做成：' + path.basename(cmd)); };
if (!fs.existsSync(EXE)) die('还没有 Review.exe，先跑 node build.cjs'); const bin = fs.readFileSync(EXE), page = fs.readFileSync(path.join(__dirname, 'index.html'), 'utf8').replace(/\r\n/g, '\n');
if (![page, page.replace(/\n/g, '\r\n')].some(s => bin.includes(s))) die('Review.exe 是旧的，里面的界面和 index.html 对不上，先跑 node build.cjs');
run(process.execPath, [path.join(__dirname, 'web.cjs')]);
fs.rmSync(DIST, { recursive: true, force: true }); const DOCS = ['AGENTS.md', 'README.md', 'README.zh-CN.md', 'LICENSE'], put = (dir, L) => { fs.mkdirSync(path.join(TMP, dir), { recursive: true }); for (const [from, to] of L) fs.copyFileSync(path.join(ROOT, from), path.join(TMP, dir, to || path.basename(from))); };
const app = [['Review.exe'], ...DOCS.map(f => [f]), ['THIRD-PARTY-NOTICES.md']], out = s => path.join(DIST, `Review-${V}-${s}`);
// 便携包带一个空的 data 文件夹：意见就存在旁边，整个文件夹拷到哪里都能接着用
const zip = (dir, f) => run(path.join(process.env.WINDIR || 'C:/Windows', 'System32/tar.exe'), ['-a', '-c', '-f', f, '-C', path.join(TMP, path.dirname(dir)), path.basename(dir)]);
put('portable/Review', app); fs.mkdirSync(path.join(TMP, 'portable/Review/data')); zip('portable/Review', out('portable.zip'));
put('web/Review-web', [['docs/index.html', 'Review.html'], ...DOCS.map(f => [f])]); zip('web/Review-web', out('web.zip'));
put('setup', app); run('powershell', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', path.join(__dirname, 'msi.ps1'), '-Stage', path.join(TMP, 'setup'), '-Out', out('setup.msi'), '-Version', V, '-Icon', path.join(__dirname, 'icon.ico')]);
fs.rmSync(TMP, { recursive: true, force: true }); const L = fs.readdirSync(DIST).sort(); fs.writeFileSync(path.join(DIST, 'SHA256SUMS.txt'), L.map(f => createHash('sha256').update(fs.readFileSync(path.join(DIST, f))).digest('hex') + '  ' + f + '\n').join(''));
for (const f of L) console.log(f + '  ' + (fs.statSync(path.join(DIST, f)).size / 1024).toFixed(0) + ' KB');
