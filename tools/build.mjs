import fs from 'node:fs'
import {fileURLToPath} from 'node:url'
import {compileGuest} from '../../KernSDK/tools/packaging/rust.mjs'
import {warnF64} from '../../KernSDK/tools/packaging/f64.mjs'
import {generate} from './compiler.mjs'
process.chdir(fileURLToPath(new URL('..',import.meta.url)))
const kind=process.argv[2]||'preview'
if(!['check','device','preview'].includes(kind))throw Error('check | preview | device')
const result=await generate('project','build')
fs.mkdirSync('dist',{recursive:true})
const out='build/stardust.wasm'
compileGuest('src/main.rs',out,[],{memory:result.memory,stack:12})
warnF64(fs.readFileSync(out),'stardust')
if(kind!=='check') {
  const {preview}=await import('./preview.mjs');await preview(result.p)
}
if(kind==='device') {
  const {pack}=await import('./package.mjs');pack(result)
}
