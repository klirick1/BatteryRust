const fs = require('node:fs');
const vm = require('node:vm');
const path = require('node:path');

const html = fs.readFileSync(path.join(__dirname, '..', 'dashboard.html'), 'utf8');
const scripts = [...html.matchAll(/<script\b([^>]*)>([\s\S]*?)<\/script>/gi)]
  .filter(match => !/\bsrc\s*=/.test(match[1]));
if (!scripts.length) throw new Error('No inline dashboard scripts found');
scripts.forEach((match, index) => {
  new vm.Script(match[2], { filename: 'dashboard.html:inline-' + (index + 1) });
});
console.log('Dashboard JavaScript syntax OK (' + scripts.length + ' script(s))');
