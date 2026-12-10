// gjs tests/run-gjs.js [feed.xml]   (레거시 방식 imports 사용)
imports.searchPath.unshift(GLib_dirname());
function GLib_dirname() {
    const f = imports.gi.Gio.File.new_for_path(imports.system.programInvocationName);
    return f.get_parent().get_path();
}
const {GLib} = imports.gi;
const dir = GLib_dirname();
imports.searchPath.unshift(dir + '/../shared');
const Core = imports.rssCore;
const [, cases] = GLib.file_get_contents(dir + '/cases.js');
const run = new Function(new TextDecoder().decode(cases) + '; return runCases;')();
let live = null;
if (ARGV[0]) live = new TextDecoder().decode(GLib.file_get_contents(ARGV[0])[1]);
imports.system.exit(run(Core, print, live) ? 1 : 0);
