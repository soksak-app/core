import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

test("native API test bindings belong to the standalone bootstrap package", async () => {
 const {hostApiOutputPaths}=await import("../check-host-api.mjs");
 const paths=hostApiOutputPaths();
 assert.ok(paths.some(([key,path])=>key==="wails"&&path==="packages/host/go/tests/platform/darwin/standalone/bindings/native_api.go"));
 assert.ok(paths.some(([key,path])=>key==="wailsDiagnostics"&&path==="packages/host/go/tests/platform/darwin/standalone/bindings/native_api_diagnostics.go"));
 assert.equal(paths.some(([,path])=>path.startsWith("packages/host/go/tests/platform/darwin/bindings/")),false);
 for (const path of [
  "packages/host/go/tests/platform/darwin/standalone/dynamic/native_api.go",
  "packages/host/go/tests/platform/darwin/standalone/dynamic/native_api_diagnostics.go",
  "packages/host/go/tests/platform/darwin/abi/native_api.go",
  "packages/host/go/tests/platform/darwin/standalone/testbindings/native_api.go",
  "packages/host/go/tests/platform/darwin/standalone/testdynamic/native_api.go",
  "packages/host/mygo/tests/platform/darwin/bindings/native_api.go",
 ]) assert.ok(paths.some(([,output])=>output===path), `missing declared output ${path}`);
});

test("the binding generator reads the host API declaration through its one reader and refuses another form", { timeout: 30000 }, () => {
 const folder=mkdtempSync(join(tmpdir(),"host-api-declaration-"));
 try {
  const manifest=join(folder,"host_api.json");
  const declaration={core:["sp_a"],diagnostics:[],records:[],constants:[],linux:["sp_b"]};
  const lists="where it holds exactly core, diagnostics, records, constants, linux";
  const cases=[
   [{core:["sp_a"],diagnostics:[],records:[],constants:[]},`${manifest}: the host API declaration holds the lists core, diagnostics, records, constants, ${lists}`],
   [{...declaration,darwin:[]},`${manifest}: the host API declaration holds the lists core, diagnostics, records, constants, linux, darwin, ${lists}`],
   [{...declaration,records:[{name:"sp_record"}]},`${manifest}: the list records is no list of names`],
   [{...declaration,core:["sp_a","sp_a"]},`${manifest}: sp_a is twice in the list core`],
   [{...declaration,linux:["sp_a"]},`${manifest}: sp_a is in the list core and in the list linux`],
  ];
  for (const [value,message] of cases) {
   writeFileSync(manifest,JSON.stringify(value));
   const result=spawnSync(process.execPath,[fileURLToPath(new URL("../check-host-api.mjs",import.meta.url)),"--manifest",manifest],{encoding:"utf8"});
   assert.equal(result.status,1,`${JSON.stringify(value)}: ${result.stdout}${result.stderr}`);
   assert.equal(result.stderr,`${message}\n`);
  }
 } finally {rmSync(folder,{recursive:true});}
});
