import assert from 'node:assert/strict';
import {execFileSync} from 'node:child_process';
import test from 'node:test';
import {readFileSync} from 'node:fs';
import {auditDeclarationCopies, auditDuplicateKeys, auditGoNames, auditRustNames, auditWorkbenchExposure, declarationCopies, goUnregistered, regionElements, rustUnregistered, withRegions} from '../check-exposure.mjs';
import { urlPath } from "../url-path.mjs";
import {repositoryWorkbenches, workbenchImplementations} from '../workbench-implementations.mjs';

test('exposure audit checks published shared and orientation-specific section implementations',{timeout:10000},()=>{
 const output=execFileSync(process.execPath,[urlPath(new URL('../check-exposure.mjs', import.meta.url))],{encoding:'utf8',stdio:'pipe'});
 assert.match(output,/Exposure checks passed: core/);
});

const table=(rows)=>["## Workbench implementations","","| Workbench | Packages | Language | Applications |","| --- | --- | --- | --- |",...rows,""].join("\n");
const workbenches=repositoryWorkbenches(urlPath(new URL('../../',import.meta.url)));
const declarationNames=['exposure.json','shortcuts.json','workbench.json'];

test('each language host library and each workbench that does not hold the source hold their copies of the declarations',{timeout:1000},()=>{
 const copies=declarationCopies(workbenchImplementations(table([
  '| page | `packages/workbench`, `packages/soksak` | JavaScript | `web` |',
  '| bench | `packages/bench` | Rust | `bench` |',
 ])));
 assert.deepEqual(copies.filter(({copy})=>!copy.includes('/tests/testdata/')),[
  {source:'packages/workbench/workbench.json',copy:'packages/host/go/src/workbench.json'},
  {source:'packages/workbench/workbench.json',copy:'packages/host/rust/src/workbench.json'},
  ...declarationNames.map((name)=>({source:`packages/workbench/${name}`,copy:`packages/bench/src/${name}`})),
 ]);
 const repository=declarationCopies(workbenches).map(({copy})=>copy);
 for(const {packages} of workbenches.filter(({packages})=>!packages.includes('packages/workbench'))){
  for(const name of declarationNames) assert.ok(repository.includes(`${packages[0]}/src/${name}`),`${packages[0]} holds no copy of ${name}`);
 }
});

test('a JavaScript workbench that does not hold the source of the declarations is an error that names the table',{timeout:1000},()=>{
 assert.throws(()=>declarationCopies(workbenchImplementations(table(['| web | `packages/web` | JavaScript | `web` |']))),
  /^Error: docs\/spec\/hosts.md: the JavaScript workbench web does not hold packages\/workbench, whose declarations a JavaScript package imports$/);
});

for(const [dir,name] of workbenches.filter(({packages})=>!packages.includes('packages/workbench')).flatMap(({packages})=>packages.flatMap((dir)=>declarationNames.map((name)=>[dir,name])))){
 test(`a copy of ${name} in ${dir} that differs from its source fails`,{timeout:1000},()=>{
  const copy=declarationCopies(workbenches).find((entry)=>entry.copy===`${dir}/src/${name}`);
  assert.ok(copy,`${name} has no copy in ${dir}`);
  const files={[copy.source]:'{"a":1}',[copy.copy]:'{"a":2}'};
  assert.deepEqual(auditDeclarationCopies([copy],(path)=>files[path]),[
   `${copy.copy} differs from ${copy.source}; run node scripts/check-exposure.mjs --write`,
  ]);
 });
}

test('a copy of workbench.json in a language host library that differs from its source fails',{timeout:1000},()=>{
 const files={'declaration/workbench.json':'{"a":1}\n','go/workbench.json':'{"a":1}\n','rust/workbench.json':'{"a":2}\n'};
 const copies=[
  {source:'declaration/workbench.json',copy:'go/workbench.json'},
  {source:'declaration/workbench.json',copy:'rust/workbench.json'},
 ];
 assert.deepEqual(auditDeclarationCopies(copies,(path)=>files[path]),[
  'rust/workbench.json differs from declaration/workbench.json; run node scripts/check-exposure.mjs --write',
 ]);
});

const declared={status:[{name:'core.layout'}],commands:[{name:'core.space.add'}],element:[{name:'core.chrome.left'}]};
const goSource=(text)=>[{path:'packages/bench/src/fixture.go',text}];

test('a Go source of a workbench that registers an undeclared status fails',{timeout:1000},()=>{
 assert.deepEqual(auditGoNames(declared,goSource('r.Status("core.absent", read)')),[
  'packages/bench/src/fixture.go:1: status core.absent is not declared',
 ]);
});

test('a Go source of a workbench that passes a name of another kind fails',{timeout:1000},()=>{
 assert.deepEqual(auditGoNames(declared,goSource('r.Command("core.layout", run)\nb.Press(c, "core.space.add", "core.layout", "", nil)')),[
  'packages/bench/src/fixture.go:1: command core.layout is not declared',
  'packages/bench/src/fixture.go:2: element name core.space.add is not declared',
  'packages/bench/src/fixture.go:2: command core.layout is not declared',
 ]);
});

test('the Go sources of a workbench pass names that are declared',{timeout:1000},()=>{
 assert.deepEqual(auditGoNames(declared,goSource('r.Status("core.layout", read)\nr.Command("core.space.add", run)\nb.Control(c, "core.chrome.left", "core.space.add", "")')),[]);
});

const registered={status:[{name:'core.layout'}],commands:[{name:'core.space.add'}],element:[]};
const gaps=(map)=>[...map];

test('a declared status or command that no Go source of a workbench registers is a gap of the package',{timeout:1000},()=>{
 assert.deepEqual(gaps(goUnregistered('packages/bench',registered,goSource('b.Press(c, "core.chrome.left", "core.space.add", "", nil)\nread("core.layout")'))),[
  ['core.layout','packages/bench'],['core.space.add','packages/bench'],
 ]);
});

test('each registration of a Go source of a workbench counts for its kind',{timeout:1000},()=>{
 assert.deepEqual(gaps(goUnregistered('packages/bench',registered,goSource('r.Status("core.layout", read)\nr.Command("core.space.add", run)'))),[]);
 for(const call of ['r.CommandLater("core.space.add", run)','command(s, "core.space.add", run)','later(s, "core.space.add", run)','act(s, "core.space.add", run)','laterAct(s, "core.space.add", run)','laterCommand(s, "core.space.add", run)','windowAct(s, "core.space.add", run)','sectionCommand(s, "core.space.add", run)','change("core.space.add", run)','act[T](s, "core.space.add", run)']){
  assert.deepEqual(gaps(goUnregistered('packages/bench',registered,goSource(`r.Status("core.layout", read)\n${call}`))),[],call);
 }
 assert.deepEqual(gaps(goUnregistered('packages/bench',registered,goSource('r.Command("core.layout", run)\nr.Status("core.space.add", read)'))),[
  ['core.layout','packages/bench'],['core.space.add','packages/bench'],
 ],'a registration of the other kind does not count');
});

test('the entries that the view bridge registers count as registered',{timeout:1000},()=>{
 const bridge='expose.status("core.layout", read);\nexpose.command("core.space.add", hit);';
 assert.deepEqual(gaps(goUnregistered('packages/bench',registered,goSource(''),[bridge])),[]);
});

test('a declaration with a key that repeats in one object fails and names the file, the path and the key',{timeout:1000},()=>{
 assert.deepEqual(auditDuplicateKeys([{path:'packages/x/workbench.json',text:'{"themes":[{"dark":{"bg2":"#171923","bg0":"#000000","bg2":"#171923"}}]}'}]),[
  'packages/x/workbench.json: /themes/0/dark repeats the key "bg2"',
 ]);
});

test('keys of different objects, and of array items, are not repeated keys',{timeout:1000},()=>{
 assert.deepEqual(auditDuplicateKeys([{path:'x.json',text:'{"a":{"bg2":1},"b":{"bg2":1},"c":[{"id":1},{"id":2}]}'}]),[]);
});

test('the repeated key of a string value that holds a space is found',{timeout:1000},()=>{
 assert.deepEqual(auditDuplicateKeys([{path:'x.json',text:'{"d":"테마가 색과","d":"테마가 색과"}'}]),['x.json: / repeats the key "d"']);
});

test('every declaration copy and source is free of repeated keys',{timeout:10000},()=>{
 const files=declarationCopies(workbenches).flatMap(({source,copy})=>[source,copy]).filter((path)=>path.endsWith('.json'))
  .map((path)=>({path,text:readFileSync(new URL(`../../${path}`,import.meta.url),'utf8')}));
 assert.deepEqual(auditDuplicateKeys(files),[]);
});

test('a Rust source of a workbench that quotes a name of core that no kind declares fails at its line',{timeout:1000},()=>{
 const rust=(text)=>[{path:'packages/bench/src/fixture.rs',text}];
 assert.deepEqual(auditRustNames(declared,rust('Bound::new(binder, "core.chrome.left", child)\n    .id("core.list.scroll")\ndraw.press("core.space.add", json!({}))\nread("core.layout")')),[
  'packages/bench/src/fixture.rs:2: core.list.scroll is not declared',
 ]);
 assert.deepEqual(auditRustNames(declared,rust('.id("list-scroll")\n// the element core.absent of the page')),[]);
});

test('a Rust workbench registers a status by an arm of read_status or read_surface_status, a command by any other arm and an element name by writing it',{timeout:1000},()=>{
 const rust=(text)=>[{path:'packages/bench/src/fixture.rs',text}];
 const exposes={status:[{name:'core.layout'}],commands:[{name:'core.space.add'},{name:'core.layout'}],element:[{name:'core.chrome.left'}]};
 const source=[
  'fn read_status(name: &str) -> Option<Value> {\n    match name {\n        "core.layout" => Some(layout()),\n        _ => None,\n    }\n}\n',
  'fn run(command: &str) {\n    match command {\n        "core.other"\n        | "core.space.add" => add(),\n        "core.layout" => layout(),\n        _ => {}\n    }\n}\n',
  'Bound::new(binder, "core.chrome.left", child)\n',
 ].join('');
 assert.deepEqual(gaps(rustUnregistered('packages/bench',exposes,rust(source))),[]);
 assert.deepEqual(gaps(rustUnregistered('packages/bench',exposes,rust(source.replace('"core.layout" => layout(),\n','')))),[['core.layout','packages/bench']],
  'an arm of read_status registers no command');
 assert.deepEqual(gaps(rustUnregistered('packages/bench',exposes,rust(source.replace('"core.layout" => Some(layout()),\n','')))),[['core.layout','packages/bench']],
  'an arm of another function registers no status');
 assert.deepEqual(gaps(rustUnregistered('packages/bench',exposes,rust(source.replace('fn read_status(','fn read_surface_status(')))),[],
  'an arm of read_surface_status registers the status that a request reads on a surface');
 assert.deepEqual(gaps(rustUnregistered('packages/bench',exposes,rust(source.replace('| "core.space.add" => add(),','| "core.spaces" => add(),\n        _ if draw.press("core.space.add") => {}')))),[['core.space.add','packages/bench']],
  'a quoted command outside an arm is not run');
 assert.deepEqual(gaps(rustUnregistered('packages/bench',exposes,rust(source.replace('"core.chrome.left"','"core.chrome.right"')))),[['core.chrome.left','packages/bench']]);
 assert.deepEqual(gaps(rustUnregistered('packages/bench',exposes,rust(source.replace('"core.layout" => Some(layout()),\n','')),['expose.status("core.layout", read);'])),[]);
 assert.deepEqual(gaps(rustUnregistered('packages/bench',exposes,rust(source.replace('| "core.space.add" => add(),','=> add(),')
  .concat('named! {\n    ShellCommand, SHELL_COMMANDS {\n        SpaceAdd = "core.space.add",\n    }\n}\n')))),[],
  'a row of a command table registers its command');
});

test('a gap of rule 2 fails unless an open item of its workbench lists it, and each row is read with the reader of its language',{timeout:1000},()=>{
 const rows=[{name:'web',packages:['packages/web'],language:'JavaScript',applications:['web']},{name:'bench',packages:['packages/bench'],language:'Rust',applications:['bench']}];
 const readers={JavaScript:()=>({errors:['packages/web/a.js:1: core.x is not declared'],gaps:new Map()}),Rust:()=>({errors:[],gaps:new Map([['core.layout','packages/bench']])})};
 const exemption=(open,ids)=>({file:'docs/features.md',item:'F1',open,workbench:'bench',lists:{cases:[],names:ids,hostCalls:[]}});
 assert.deepEqual(auditWorkbenchExposure(rows,readers,[]),[
  'packages/web/a.js:1: core.x is not declared',
  'packages/bench: bench is missing the declared name core.layout, and no open item of bench lists it under Names:',
 ]);
 assert.deepEqual(auditWorkbenchExposure(rows,readers,[exemption(true,['core.layout'])]),['packages/web/a.js:1: core.x is not declared']);
 assert.deepEqual(auditWorkbenchExposure(rows,readers,[exemption(true,['core.layout','core.space.add'])]).slice(1),[
  'docs/features.md: F1 lists the declared name core.space.add under Names:, and bench is not missing it',
 ]);
 assert.deepEqual(auditWorkbenchExposure(rows,readers,[exemption(false,['core.layout'])]).slice(1),[
  'docs/features.md: F1 is closed, and bench is still missing the declared name core.layout that it lists',
  'packages/bench: bench is missing the declared name core.layout, and no open item of bench lists it under Names:',
 ]);
});

test('a Go source that runs a process with exec.Command names no command of the workbench',{timeout:1000},()=>{
 assert.deepEqual(auditGoNames(declared,goSource('out, err := exec.Command("node", "../../../scripts/layout-wasm.mjs").Output()')),[]);
});

test('the elements of a region tree and their parts are carried by each workbench, and an undeclared one is a finding',{timeout:1000},()=>{
 const tree={kind:'Each',item:{kind:'pick',expose:'core.a',select:{command:'core.run'}},cases:{x:{kind:'field',expose:'core.b'}}};
 const names=regionElements(tree,{pick:['current','option'],field:['suggest']});
 assert.deepEqual(names,['core.a','core.a.current','core.a.option','core.b']);
 const read=withRegions({Go:()=>({errors:[],gaps:new Map([['core.a.option','bench'],['core.c','bench']])})},names,new Set(['core.a','core.a.option','core.b']));
 const {errors,gaps}=read.Go({});
 assert.deepEqual(errors,['docs/spec/regions: element core.a.current is not declared']);
 assert.deepEqual([...gaps.keys()],['core.c']);
});
