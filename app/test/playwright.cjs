// 找 playwright：环境变量指定的、装在本项目里的、仓库旁边工具箱里的，依次试
const path = require('path');
for (const p of [process.env.REVIEW_PLAYWRIGHT && path.resolve(process.env.REVIEW_PLAYWRIGHT), 'playwright', path.join(__dirname, '../../../video-toolchain/node/node_modules/playwright')]) if (p) try { module.exports = require(p); return; } catch {}
console.log('playwright not found. Run npm install once in the app folder'); process.exit(1);
