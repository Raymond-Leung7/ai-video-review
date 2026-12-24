// 改了源码以后跑这个：node build.cjs。编好、自检全过，才换掉上一层的 Review.exe；加 quick 就不查窗口。窗口正开着也能换，关掉重开就是新的。网页版（docs/index.html）一起拼好。要做下载包，接着跑 node pack.cjs
const { spawnSync, spawn } = require('child_process'), fs = require('fs'), path = require('path'), os = require('os'), near = path.join(__dirname, '../../cache/审片-build'), CACHE = process.env.REVIEW_CACHE ? path.resolve(process.env.REVIEW_CACHE) : fs.existsSync(near) ? near : '';
const dirs = CACHE ? { CARGO_HOME: path.join(CACHE, 'cargo'), CARGO_TARGET_DIR: path.join(CACHE, 'target') } : {}, HOME = path.resolve(__dirname, dirs.CARGO_HOME || process.env.CARGO_HOME || path.join(os.homedir(), '.cargo')), TARGET = path.resolve(__dirname, dirs.CARGO_TARGET_DIR || process.env.CARGO_TARGET_DIR || 'target'), NEW = path.join(TARGET, 'release/review.exe');   // 有缓存目录就用它，没有就按 cargo 自己的默认
const remap = `target.'cfg(windows)'.rustflags=['--remap-path-prefix=${HOME}=cargo', '--remap-path-prefix=${__dirname}=src']`;   // 别把本机路径编进 exe
const EXE = path.join(__dirname, '..', 'Review.exe'), quick = process.argv.includes('quick');
const run = (cmd, args, env) => { const r = spawnSync(cmd, args, { cwd: __dirname, stdio: 'inherit', windowsHide: true, env: { ...process.env, ...env } }); if (r.status !== 0) { console.log('没过，exe 没动'); process.exit(1); } };
for (const [, js] of fs.readFileSync(path.join(__dirname, 'index.html'), 'utf8').matchAll(/<script>(.*?)<\/script>/gs)) new (require('vm').Script)(js, { filename: 'index.html' });      // 界面语法不对就别编了
run(process.execPath, ['web.cjs']); run('cargo', ['build', '--release', '--locked', '--config', remap], dirs);
// 几套自检一套一套跑：里面有计时的，同时跑会互相拖慢，结果不准。web 和 win 用的测试片也是 run 造的
const test = t => new Promise(r => spawn(process.execPath, [path.join('test', t + '.cjs')], { cwd: __dirname, stdio: 'inherit', windowsHide: true, env: { ...process.env, REVIEW_EXE: NEW } }).on('exit', c => r(c === 0)));
(async () => {
  const good = await test('run') && await test('web') && (quick || await test('win')); if (!good) { console.log('没过，exe 没动'); process.exit(1); }
  for (const f of fs.readdirSync(path.dirname(EXE))) if (/^Review\.old-\d+\.exe$/.test(f)) try { fs.unlinkSync(path.join(path.dirname(EXE), f)); } catch {}
  if (fs.existsSync(EXE)) fs.renameSync(EXE, EXE.replace(/\.exe$/, `.old-${Date.now()}.exe`)); fs.copyFileSync(NEW, EXE); console.log('换好了：' + EXE);
})();
