// 拼出网页版：node web.cjs。index.html 和 web.js 合成一个文件，放到 docs/index.html，GitHub Pages 直接能用，下载下来双击也能用
const fs = require('fs'), path = require('path'), read = f => fs.readFileSync(path.join(__dirname, f), 'utf8').replace(/\r\n/g, '\n'), OUT = path.join(__dirname, '../docs/index.html');
// 网页只许用自己和你选的片子，连不出去，所以传不走任何东西
const RULE = `<meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data:; media-src blob:; base-uri 'none'; form-action 'none'">`, PHONE = '<meta name="viewport" content="width=device-width">', INFO = '<meta name="description" content="Watch a video made by an AI, click what looks wrong, and hand the notes to the AI. 看片、点出哪里不对、把意见交给 AI。">';
const swap = (s, from, to) => { if (s.split(from).length !== 2) throw Error('index.html 里找不到要换的地方：' + from.slice(0, 40)); return s.replace(from, () => to); };
let page = read('index.html'); const guard = page.match(/<script>\n\/\/ 这个文件只是界面的源码[^]*?<\/script>/)[0];
page = swap(page, '<meta charset="utf-8">', ['<meta charset="utf-8">', RULE, PHONE, INFO].join('\n')); page = swap(page, guard, `<script>\n${read('web.js').trim()}\n</script>`);
fs.mkdirSync(path.dirname(OUT), { recursive: true }); fs.writeFileSync(OUT, page); console.log('网页版：' + OUT);
