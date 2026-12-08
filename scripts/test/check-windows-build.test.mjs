// Verifies the result of the Windows compile check target and its connection to check-host-files at the ownership boundary of the target.
import test from 'node:test';
import assert from 'node:assert/strict';
import {resolve} from 'node:path';
import {spawnSync} from 'node:child_process';
const root=resolve(import.meta.dirname,'../..');
test('the Windows build check compiles the Go host source in the default and diagnostics builds',{timeout:600000},()=>{
 const result=spawnSync('make',['check-windows-build'],{cwd:root,encoding:'utf8',timeout:590000});
 assert.equal(result.status,0,result.stdout+result.stderr);
 assert.match(result.stdout,/PASS: Go host library for windows\/arm64/);
 assert.match(result.stdout,/PASS: Go diagnostics host library for windows\/arm64/);
 assert.match(result.stdout,/PASS: Wails framework adapter for windows\/arm64/);
 assert.match(result.stdout,/PASS: mygo framework adapter for windows\/arm64/);
 assert.match(result.stdout,/PASS: Wails diagnostics framework adapter for windows\/arm64/);
 assert.match(result.stdout,/PASS: mygo diagnostics framework adapter for windows\/arm64/);
});
test('check-host-files runs the Windows build check',{timeout:30000},()=>{
 // check-host-debug compiles the debug apps of macOS and Linux with the native test libraries, which the make file of Windows does
 // not build, so the dry run takes it as done on every system.
 const result=spawnSync('make',['-n','-o','check-host-debug','check-host-files'],{cwd:root,encoding:'utf8',timeout:20000});
 assert.equal(result.status,0,result.stdout+result.stderr);
 assert.match(result.stdout,/GOOS=windows GOARCH=arm64 go build \.\/src\/\.\.\./);
 assert.match(result.stdout,/GOOS=windows GOARCH=arm64 go build -tags diagnostics \.\/src\/\.\.\./);
});
