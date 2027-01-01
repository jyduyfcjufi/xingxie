// Independent synthetic workload. All generated files stay in a temp folder.
import fs from 'node:fs'
import path from 'node:path'
import os from 'node:os'
import assert from 'node:assert/strict'
import {generate} from '../tools/compiler.mjs'
import {load} from '../tools/host.mjs'
import {compileGuest} from '../../KernSDK/tools/packaging/rust.mjs'
const root=fs.mkdtempSync(path.join(os.tmpdir(),'stardust-large-'))
try{
  const project=root+'/project',build=root+'/build'
  fs.cpSync('src',root+'/src',{recursive:true});fs.cpSync('project/art',project+'/art',{recursive:true})
  const p=JSON.parse(fs.readFileSync('project/story.json'));p.nodes={};p.entry='n0'
  const count=30000
  for(let i=0;i<count;i++){
    const node=p.nodes['n'+i]={scene:'night',text:'第'+i+'行。这里是分块加载、换页和远距离跳转的测试文本。'}
    if(i%6000===0||i===count-2)node.chapter='段'+i
    if(i===count-2){node.text='选择';node.choices=[{label:'完成',to:'n29999'}]}
    else if(i===count-1)node.end=true
    else node.next='n'+(i+1)
  }
  fs.writeFileSync(project+'/story.json',JSON.stringify(p))
  const {memory,blocks}=await generate(project,build)
  const file=build+'/large.wasm';compileGuest(root+'/src/main.rs',file,[],{memory,stack:12})
  const h=await load(file),id=h.open(212,520)
  const tap=(x=101,y=180)=>{h.touch(id,'down',x,y);h.advance(20);h.touch(id,'up',x,y);h.advance(20)}
  const state=()=>new TextDecoder().decode(h.invoke('state'))
  const requests=()=>h.emitted.filter(e=>e.name==='need'&&new DataView(e.data.buffer,e.data.byteOffset).getUint32(0,true)>=512).length
  h.advance(1000);assert.equal(requests(),0);tap(107,255)
  const boundary=blocks[1].first
  for(let i=0;i<boundary+1;i++){assert.equal(state(),'n'+i);tap();tap()}
  assert.equal(requests(),2)
  h.touch(id,'down',50,170);h.touch(id,'up',50,308);h.advance(50);tap(105,237)
  assert.equal(state(),'n29998');assert.equal(requests(),3)
  tap(110,282);assert.equal(state(),'n29999');assert.equal(h.view(id).errors,0)
  const saves=new Map();for(const e of h.emitted)if(e.name==='save'){const s=new TextDecoder().decode(e.data);saves.set(s.split('=')[0],s)}
  const resume=await load(file);for(const line of saves.values())resume.invoke('restore',Buffer.from(line))
  const rid=resume.open(212,520);resume.advance(1000);resume.touch(rid,'down',105,250);resume.touch(rid,'up',105,250);resume.advance(20)
  assert.equal(new TextDecoder().decode(resume.invoke('state')),'n29999')
  h.touch(id,'down',36,218);h.touch(id,'up',163,218);h.advance(40);assert.equal(state(),'n29998')
  h.advance(400);h.touch(id,'down',36,218);h.touch(id,'up',163,218);h.advance(40);assert.equal(state(),'n'+(boundary+1));assert.equal(requests(),3)
  console.log({count,blocks:blocks.length,reads:requests(),wasmBytes:h.guest.memory.buffer.byteLength,staticEnd:h.guest.__heap_base.value})
  h.close(id);resume.close(rid)
}finally{fs.rmSync(root,{recursive:true,force:true})}
