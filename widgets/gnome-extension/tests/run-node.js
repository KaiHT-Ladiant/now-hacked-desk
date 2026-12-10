// node tests/run-node.js [feed.xml]
const fs = require('fs'), path = require('path');
const load = f => fs.readFileSync(path.join(__dirname, f), 'utf8');
const Core = new Function(load('../shared/rssCore.js') +
  '; return {parseFeed, formatRelativeKst, formatKstClock, resolveLink, mergeGuids, notifySafe, categoryColors};')();
const run = new Function(load('cases.js') + '; return runCases;')();
const live = process.argv[2] ? fs.readFileSync(process.argv[2], 'utf8') : null;
process.exit(run(Core, console.log, live) ? 1 : 0);
