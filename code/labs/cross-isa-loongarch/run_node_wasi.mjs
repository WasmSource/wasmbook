// 使用 Node.js 18/20/22 内置的 node:wasi（底层为 Google V8 原生 JIT 后端，原生支持 x86_64 / arm64 / loong64）
// 零第三方 npm 依赖直接执行同一份 WASI Preview 1 .wasm 二进制文件。
import { readFile } from 'node:fs/promises';
import { WASI } from 'node:wasi';
import { argv } from 'node:process';

const wasmPath = argv[2] || './portable_workload.wasm';
const wasi = new WASI({
  version: 'preview1',
  args: [wasmPath],
  env: {},
});

const bytes = await readFile(wasmPath);
const wasm = await WebAssembly.compile(bytes);
const instance = await WebAssembly.instantiate(wasm, wasi.getImportObject());
wasi.start(instance);
