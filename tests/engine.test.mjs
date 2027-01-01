import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import path from 'node:path'
import os from 'node:os'
import {load} from '../tools/host.mjs'
import {findF64} from '../../KernSDK/tools/packaging/f64.mjs'
import {compileGuest} from '../../KernSDK/tools/packaging/rust.mjs'
import {compile,generate} from '../tools/compiler.mjs'

const wasm='build/stardust.wasm'
const sample=JSON.parse(fs.readFileSync('project/story.json'))
const decoder=new TextDecoder()
async function run(t,save='',file=wasm) {
  const h=await load(file)
  if(save)h.invoke('restore',Buffer.from(save+'\n'))
  const id=h.open(212,520),v=h.view(id)
  t.after(()=>{assert.equal(v.errors,0);assert.equal(v.closing,false);h.close(id);assert.equal(h.nodes.size,0)})
  const wait=ms=>{for(let n=0;n<ms;n+=40)h.advance(40)}
  const touch=(phase,x,y,finger=0)=>{h.touch(id,phase,x,y,finger);h.advance(20)}
  const tap=(x=92,y=211)=>{touch('down',x,y);touch('up',x,y)}
  const swipe=(dx,dy)=>{touch('down',65,224);touch('move',65+dx,224+dy);touch('up',65+dx,224+dy)}
  const hold=(x,y)=>{touch('down',x,y);wait(600);touch('up',x,y)}
  const status=(name='state')=>decoder.decode(h.invoke(name))
  const latest=()=>decoder.decode(h.emitted.findLast(e=>e.name==='save').data)
  wait(1200);assert.ok(v.opened)
  return {h,id,v,wait,tap,swipe,hold,touch,latest,state:()=>status(),mode:()=>status('screen'),start:()=>tap(105,256)}
}

test('compiler rejects invalid graphs, broken assets, unguarded input and unreachable states',()=>{
  const sizes=[{w:116,h:270},{w:116,h:270},{w:156,h:234},{w:76,h:26},{w:192,h:236},{w:202,h:194}]
  for(const patch of [s=>s.nodes.focus.next='missing',s=>s.scenes.gold.background='nope',s=>s.nodes.choose.choices[0].set={ghost:1},s=>s.scenes.night.actors[0].blink[1]=900,s=>s.nodes.finish.choices=[],s=>s.nodes.dead={scene:'night',end:true,text:'x'},s=>s.nodes.choose.choices.map(c=>c.when=['light','==',5]),s=>s.nodes.focus.text='x\u0000',s=>s.nodes.focus.nexxt='choose']){
    const p=structuredClone(sample);patch(p);assert.throws(()=>compile(p,sizes))
  }
  assert.doesNotThrow(()=>compile(sample,sizes))
})
test('reject other screen sizes, no f64 operations',async()=>{
  const h=await load(wasm);h.open(336,480);assert.throws(()=>h.advance(1000),/-95/)
  assert.equal(findF64(fs.readFileSync(wasm)).length,0)
})
test('typewriter, branch effects, single rewind despite system callback, history and second branch',async t=>{
  const a=await run(t);a.start();a.tap();assert.equal(a.state(),'focus');a.tap();assert.equal(a.state(),'choose')
  a.tap(90,280);assert.equal(a.state(),'warm');const first=a.latest();a.wait(1700);a.tap();assert.equal(a.state(),'check')
  a.swipe(84,0);a.h.invoke('back');assert.equal(a.state(),'warm');assert.equal(a.mode(),'play')
  a.swipe(0,-90);assert.equal(a.mode(),'history');a.tap(73,141);assert.equal(a.state(),'choose')
  a.tap(90,338);assert.equal(a.state(),'cold');a.wait(1800);a.tap();assert.equal(a.state(),'check')
  const other=a.latest();assert.notEqual(first,other);a.tap(81,281);assert.equal(a.state(),'rainEnd');a.wait(1000);a.tap();assert.equal(a.mode(),'ending');a.tap();assert.equal(a.mode(),'title')
})
test('hold, dual touch and cancel do not advance, sleep stops frames, idle waits for input',async t=>{
  const a=await run(t);a.start();a.wait(7200);assert.equal(a.v.interval,0)
  a.hold(85,130);assert.equal(a.mode(),'hidden');a.tap();assert.equal(a.mode(),'play')
  for(const phase of ['down','up']) for(let i=0;i<2;i++)a.touch(phase,42+90*i,185,i)
  assert.equal(a.mode(),'hidden');a.tap();a.touch('down',82,163);a.touch('cancel',82,163);a.touch('up',82,163);assert.equal(a.state(),'focus')
  a.h.pause(a.id);const n=a.v.submits;a.wait(1200);assert.equal(n,a.v.submits);a.h.pause(a.id,false)
  a.swipe(0,88);assert.equal(a.mode(),'menu');a.tap(105,245);assert.equal(a.state(),'choose')
})
test('slot, restore before open, confirm overwrite, delete and corrupted bookmark',async t=>{
  const a=await run(t);a.start();a.swipe(0,85);a.tap(50,145);assert.equal(a.mode(),'save');a.tap(77,184);assert.equal(a.mode(),'play')
  a.swipe(0,85);a.tap(50,145);a.tap(77,184);assert.equal(a.mode(),'overwrite');a.tap(90,288)
  a.wait(1500);a.tap();a.tap(90,336);assert.equal(a.state(),'cold')
  const save=a.latest();const b=await run(t,save);b.start();assert.equal(b.state(),'cold')
  b.swipe(0,90);b.tap(140,145);b.tap(80,225);assert.equal(b.state(),'focus')
  b.swipe(0,90);b.tap(140,145);b.hold(70,225);assert.equal(b.mode(),'delete');b.tap(96,287);b.tap(73,225);assert.equal(b.mode(),'load')
  const c=await run(t,save.slice(0,-1)+'!');c.start();assert.equal(c.state(),'focus')
})
test('auto stops before choices, tilt and configurable hold, gallery unlocks persist',async t=>{
  const a=await run(t);a.tap(140,358);assert.equal(a.mode(),'gallery');a.tap(100,143);assert.equal(a.mode(),'gallery');a.tap(95,451)
  a.start();a.swipe(0,89);a.tap(56,193);a.wait(7200);assert.equal(a.state(),'choose');a.tap(100,278)
  a.swipe(0,89);a.tap(55,385);assert.equal(a.mode(),'settings');a.tap(81,185);a.tap(85,278);a.tap(148,460);a.tap(75,437)
  assert.ok(a.v.accel>0);a.h.accel(a.id,0,0,9807);a.wait(80);a.h.accel(a.id,5000,-4000,7000);a.wait(80)
  a.hold(104,235);assert.equal(a.state(),'check');a.wait(800);assert.equal(a.state(),'check')
  const b=await run(t,a.latest());b.tap(151,358);b.tap(100,211);assert.equal(b.mode(),'art');b.tap(102,45);assert.equal(b.mode(),'gallery')
  b.tap(100,278);assert.equal(b.mode(),'gallery')
})
test('long mixed Unicode pages, deterministic jump, hold-to-skip stops on release, gallery pan and loop guard',async t=>{
  const dir=fs.mkdtempSync(path.join(os.tmpdir(),'xingxie-'))
  t.after(()=>fs.rmSync(dir,{recursive:true,force:true}))
  fs.cpSync('src',dir+'/src',{recursive:true});fs.cpSync('project/art',dir+'/project/art',{recursive:true})
  const p=structuredClone(sample);p.nodes.focus.text='演出分页测试。AB，调试。'.repeat(20);p.scenes.night.panorama=424
  p.nodes.finish={scene:'night',text:'环路',next:'finish'}
  fs.writeFileSync(dir+'/project/story.json',JSON.stringify(p));const out=dir+'/build';const {memory}=await generate(dir+'/project',out)
  compileGuest(dir+'/src/main.rs',out+'/long.wasm',[],{memory,stack:12})
  const a=await run(t,'',out+'/long.wasm');a.start();const old=a.latest();a.tap();a.tap();assert.equal(a.state(),'focus');assert.notEqual(a.latest(),old)
  a.hold(93,203);const px=a.h.pixels(a.id);a.swipe(80,0);assert.equal(a.mode(),'hidden');assert.notDeepEqual(a.h.pixels(a.id),px);a.tap()
  a.swipe(0,86);a.tap(50,390);a.tap(80,278);a.tap(149,450);a.tap(90,441);a.hold(112,131);const released=a.latest();a.wait(800);assert.equal(released,a.latest());assert.equal(a.state(),'focus')
  a.swipe(0,86);a.tap(96,233);assert.equal(a.state(),'choose');a.tap(100,282);a.swipe(0,80);a.tap(100,239);a.tap(78,280);assert.equal(a.state(),'finish');a.swipe(0,90);a.tap(108,245);assert.equal(a.mode(),'menu');assert.equal(a.state(),'finish')
})

test('picture changes without blank frames, pause freezes motion and old textures survive a fast return',async t=>{
  const a=await run(t);a.wait(7000)
  const pixels=()=>Buffer.from(a.h.pixels(a.id).buffer);a.touch('down',105,256);const first=pixels();a.touch('up',105,256)
  assert.ok(pixels().equals(first))
  a.wait(80);const middle=pixels();assert.ok(!middle.equals(first))
  a.h.pause(a.id);a.wait(500);assert.ok(pixels().equals(middle));a.h.pause(a.id,false)
  a.wait(600);assert.ok(!pixels().equals(middle))
  a.swipe(0,72);a.wait(40);a.tap(138,330);a.wait(40);a.tap(100,140);a.wait(40);a.tap(106,44);a.wait(360)
  assert.equal(a.mode(),'gallery');assert.equal(a.v.interval,0)
})
test('twelfth manual slot across restart and previous 4-slot storage migration',async t=>{
  const a=await run(t);a.start();a.swipe(0,86);a.tap(48,133)
  for(let p=0;p<3;p++)a.swipe(0,-83)
  a.tap(66,339);assert.equal(a.mode(),'play');a.wait(1200);a.tap();assert.equal(a.state(),'choose')
  const b=await run(t,a.latest());b.tap(133,304);for(let p=0;p<3;p++)b.tap(159,402);b.tap(80,349);assert.equal(b.state(),'focus')
  const old=Buffer.alloc(220);old.writeUInt32LE(0x2ee9459a);old.writeUInt16LE(2,8);old[6]=1
  for(let i=1;i<4;i++)old.writeUInt16LE(65535,8+20*i)
  let low=0,high=0;for(const n of old.subarray(0,-2)){low=(low+n)%255;high=(high+low)%255}old[218]=low;old[219]=high
  const c=await run(t,'stardust='+old.toString('hex'));c.start();assert.equal(c.state(),'warm')
})
test('guide target, persisted route color, drift, chapter navigation, and continuous rewind',async t=>{
  const a=await run(t);a.tap(55,352);assert.equal(a.mode(),'chart');a.hold(110,203);assert.equal(a.mode(),'guide');a.tap(92,311);assert.equal(a.mode(),'chart')
  const b=await run(t,a.latest());b.start();b.wait(1200);b.tap();b.wait(600);assert.equal(b.state(),'choose')
  const pixel=(x,y)=>b.h.pixels(b.id)[212*y+x];assert.ok((pixel(36,334)>>11)>(pixel(36,282)>>11))
  b.tap(95,280);b.wait(1400);b.tap();b.wait(600);assert.equal(b.state(),'check');assert.ok((pixel(36,282)>>11)<16)
  b.swipe(0,87);b.tap(138,281);assert.equal(b.state(),'warm');b.wait(200);assert.equal(b.state(),'choose');b.tap();b.wait(350);assert.equal(b.state(),'choose')
  b.swipe(0,87);b.tap(48,281);assert.equal(b.state(),'check')
})
test('grouped album, drag clamp, clean image, back to index and reversible variants',async t=>{
  const a=await run(t);a.start();a.swipe(0,80);a.tap(134,344);a.wait(400);a.tap(75,144);a.wait(7200);assert.equal(a.mode(),'art')
  const strip=()=>a.h.pixels(a.id).slice(399*212,404*212)
  const initial=strip();a.swipe(118,0);const left=strip();assert.notDeepEqual(left,initial)
  a.swipe(118,0);assert.deepEqual(strip(),left);a.tap(150,445);a.wait(7200);assert.deepEqual(strip(),left)
  a.tap(106,214);a.wait(400);assert.notDeepEqual(strip(),left);a.tap(106,214);a.wait(400);assert.deepEqual(strip(),left)
  a.tap(42,448);a.wait(400);a.tap(105,40);assert.equal(a.mode(),'gallery')
})
test('settings slider, screen wake, about utilities and confirm clearing',async t=>{
  const a=await run(t);a.tap(151,403);a.tap(52,141);assert.equal(a.mode(),'tune')
  a.touch('down',60,209);a.touch('move',186,209);a.touch('up',186,209);assert.equal(Buffer.from(a.latest().split('=')[1],'hex')[5],28)
  a.tap(103,451);a.tap(100,359);a.tap(154,456);a.start();assert.equal(a.v.awake,true);a.h.pause(a.id);assert.equal(a.v.awake,false);a.h.pause(a.id,false);assert.equal(a.v.awake,true)
  const b=await run(t);b.tap(43,404);assert.equal(b.mode(),'about');for(let i=0;i<7;i++)b.tap(80,70);assert.equal(b.mode(),'tools');b.tap(98,290);assert.equal(b.mode(),'reset');b.tap(94,274);assert.equal(b.mode(),'about')
})
