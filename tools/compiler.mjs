// JSON is an authoring format. All references, branch tests and resource paths
// are resolved here. The watch never has to parse a script or decode a PNG.
import fs from 'node:fs'
import {makeBlocks,FIRST_BLOCK} from './blocks.mjs'
import {plans} from './routes.mjs'
import path from 'node:path'
import {createHash} from 'node:crypto'
import {createRequire} from 'node:module'
const {createCanvas,loadImage}=createRequire(new URL('../../KernSDK/package.json',import.meta.url))('@napi-rs/canvas')

function check(ok, msg) { if (!ok) throw Error(msg) }
function object(v, at) { check(v && typeof v==='object' && !Array.isArray(v),at+' 需要对象'); return v }
function fields(v, keys, at) {
  for(const key of Object.keys(object(v,at))) check(keys.split(' ').includes(key),at+' 未知字段 '+key)
}
function list(v, at, max, min=0) {
  check(Array.isArray(v)&&v.length>=min&&v.length<=max,at+' 长度应为 '+min+'–'+max); return v
}
function names(v,at,max,min=1) {
  const result=list(Object.keys(object(v,at)),at,max,min)
  for (const key of result) check(/^[A-Za-z][A-Za-z0-9_]{0,47}$/.test(key),at+' 非法 ID '+key)
  return result
}
function index(arr,key,at) { const n=arr.indexOf(key);check(n>=0,at+' 未定义 '+key); return n }
function int(n,min,max,at) { check(Number.isInteger(n)&&n>=min&&n<=max,at+' 应在 '+min+'–'+max+' 之间'); return n }
function str(s,max,at,multiline=false) {
  check(typeof s==='string'&&s.isWellFormed()&&[...s].length<=max&&!/[\u0000-\u0009\u000b-\u001f\u007f]/u.test(s)&&(multiline||!s.includes('\n')),at+' 文本非法或超过 '+max+' 字')
  return JSON.stringify(s)
}
function local(dir,file,ext) {
  check(typeof file==='string'&&ext.test(file),'资源类型不支持 '+file)
  const f=fs.realpathSync(path.resolve(dir,file))
  check(f.startsWith(fs.realpathSync(dir)+path.sep),'资源必须在 project 内 '+file);return f
}

// Weighted median cut over actual RGBA colors. Reserve transparent index zero,
// then write the little endian ARGB palette and one byte per pixel for Kern.
export async function texture(file) {
  const image=typeof file==='string'?await loadImage(fs.readFileSync(file)):file, {width:w,height:h}=image
  check(w>0&&h>0&&w<=1024&&h<=1024,'图片尺寸越界 '+file)
  const ctx=createCanvas(w,h).getContext('2d');ctx.drawImage(image,0,0)
  const bytes=ctx.getImageData(0,0,w,h).data, colors=new Map(), pixels=[]
  for(let i=0;i<bytes.length;i+=4) {
    const [r,g,b,a]=bytes.subarray(i,i+4), k=(r<<24)|(g<<16)|(b<<8)|a
    if(a<7) { pixels.push(null);continue }
    if(!colors.has(k)) colors.set(k,{c:[b,g,r,a],count:0})
    const p=colors.get(k);p.count++;pixels.push(p)
  }
  function box(items) {
    const lo=[255,255,255,255],hi=[0,0,0,0];let total=0
    for(const {c,count} of items){ total+=count;for(let i=0;i<4;i++){lo[i]=Math.min(lo[i],c[i]);hi[i]=Math.max(hi[i],c[i])} }
    const weights=hi.map((n,i)=>(n-lo[i])*[.86,1.15,1,1.3][i]),range=Math.max(...weights)
    return {items,score:range*Math.sqrt(total),total,axis:weights.indexOf(range)}
  }
  const boxes=[box([...colors.values()])]
  while(boxes.length<255) {
    boxes.sort((a,b)=>b.score-a.score)
    if(!boxes[0].score)break
    const {items,total,axis}=boxes.shift();items.sort((a,b)=>a.c[axis]-b.c[axis]);let split=0,n=0
    while(n<total/2&&split<items.length-1)n+=items[split++].count
    boxes.push(box(items.slice(0,split)),box(items.slice(split)))
  }
  const data=Buffer.alloc(1024+w*h)
  boxes.forEach(({items,total},i)=>{
    const sum=[0,0,0,0]
    for(const p of items) { p.index=i+1;p.c.forEach((n,k)=>sum[k]+=n*p.count) }
    sum.forEach((n,k)=>data[4*(i+1)+k]=Math.round(n/total))
  })
  pixels.forEach((p,i)=>data[i+1024]=p?.index||0)
  return {w,h,data}
}

export function compile(p, sizes) {
  fields(p,'title subtitle package entry cover images scenes vars nodes memory compatible','project')
  check(typeof p.package==='string'&&/^[a-z][a-z0-9_]*(\.[a-z][a-z0-9_]*)+$/.test(p.package),'package 无效')
  check(p.title?.trim(),'缺少标题'); const title=str(p.title,6,'title'), sub=str(p.subtitle??'',15,'subtitle')
  const images=names(p.images,'images',254), scenes=names(p.scenes,'scenes',255), vars=names(p.vars??{},'vars',8,0), ids=names(p.nodes,'nodes',65535)
  const byId=new Map(ids.map((key,i)=>[key,i]))
  const initial=Array.from({length:8},(_,i)=>i<vars.length?int(p.vars[vars[i]],-32768,32767,vars[i]):0)
  const memory=int(p.memory??192,64,4096,'memory');check(memory%64===0,'memory 必须是 64 的倍数')
  const entry=index(ids,p.entry,'entry'), cover=index(scenes,p.cover,'cover'), assets={}
  const compatible=list(p.compatible??[],'compatible',16).map(h=>{check(typeof h==='string'&&/^[0-9a-f]{8}$/.test(h),'compatible 需要 8 位十六进制版本号');return '0x'+h})
  const output=['pub const COMPATIBLE:&[u32]=&['+compatible+'];', 'pub const TITLE:&str='+title+';','pub const SUB:&str='+sub+';',
    'pub const ENTRY:u16='+entry+';', 'pub const COVER:u8='+cover+';', 'pub const INITIAL:[i16;8]=['+initial+'];',
    'pub const REV:u32=0x'+createHash('sha256').update(JSON.stringify(p)).digest('hex').slice(0,8)+';',
    'pub static IMAGES:&[Image]=&[' ]
  for(const [i,name] of images.entries()) {
    const {w,h}=sizes[i];output.push('Image{w:'+w+',h:'+h+'},')
  }
  output.push('];','pub static SCENES:&[Scene]=&[')
  for(const key of scenes) {
    const s=p.scenes[key];fields(s,'background actors fx panorama',key)
    const bg=index(images,s.background,key), fx=index(['none','stars','snow','rain','petals'],s.fx??'none',key)
    const actors=list(s.actors??[],key,2).map(a=>{
      fields(a,'image blink x y width',key)
      const id=index(images,a.image,key), size=sizes[id], x=int(a.x??0,-424,424,key),y=int(a.y??0,-520,520,key), w=int(a.width??size.w,1,600,key)
      const h=int(Math.round(w*size.h/size.w),1,1200,key)
      let patch='None'
      if(a.blink!==undefined) {
        const [name,l,t]=list(a.blink,key,3,3), bid=index(images,name,key)
        int(l,0,size.w-sizes[bid].w,key);int(t,0,size.h-sizes[bid].h,key)
        patch='Some(('+bid+','+l+','+t+'))'
      }
      return 'Actor{image:'+id+',rect:Rect::new('+[x,y,w,h]+'),blink:'+patch+'}'
    })
    output.push('Scene{bg:'+bg+',panorama:'+int(s.panorama??212,212,848,key)+',fx:'+fx+',actors:&['+actors+']},')
  }
  output.push('];','pub const COUNT:usize='+ids.length+';')
  const rows=[],chapters=[],decisions=[],sounds=[]
  const edges=ids.map(()=>[]),albums=new Map(),thumbs=new Set()
  for(const [n,key] of ids.entries()) {
    const node=p.nodes[key]
    fields(node,'scene text speaker next choices end transition ms voice music chapter gallery variants ending hidden afterClear',key)
    for(const field of ['hidden','afterClear'])if(Object.hasOwn(node,field))check(typeof node[field]==='boolean'&&node.chapter,key+' 章节限制需要 chapter')
    if(node.ending!==undefined)check(node.end&&node.ending.trim(),key+' ending 需要 end')
    const scene=index(scenes,node.scene,key),transition=index(['cut','fade','wipe','flash','slide','shake'],node.transition??'cut',key)
    const ms=int(node.ms??480,50,5000,key), text=str(node.text,512,key,true),speaker=str(node.speaker??'',7,key)
    check(node.text.trim()&&[node.next!==undefined,node.choices!==undefined,node.end===true].filter(Boolean).length===1,key+' 必须有文本并指定 next、choices、end 之一')
    if(node.end!==undefined)check(node.end===true,key+' end 必须为 true')
    let choices=[],next=65535
    const target=id=>{const i=byId.get(id);check(i!==undefined,key+' 未定义 '+id);edges[n].push(i);return i}
    if(node.next!==undefined) next=target(node.next)
    if(node.choices!==undefined) {
      check([...node.text].length<=8&&!node.text.includes('\n')&&!node.speaker,key+' 选项提示限 8 字且无说话人')
      let fallback=false
      choices=list(node.choices,key,3,1).map(c=>{
        fields(c,'label when set add to',key);const label=str(c.label,8,key);check(c.label.trim(),key+' 空选项')
        let cond='None'
        if(c.when!==undefined) {
          const [v,op,value]=list(c.when,key,3,3)
          cond='Some(('+[index(vars,v,key),index(['==','!=','>','>=','<','<='],op,key),int(value,-32768,32767,key)]+'))'
        } else fallback=true
        const changes=[]
        for(const kind of ['set','add'])for(const [v,value] of Object.entries(object(c[kind]??{},key))) {
          changes.push('('+[index(vars,v,key),kind==='add',int(value,-32768,32767,key)]+')')
        }
        return 'Choice{label:'+label+',when:'+cond+',changes:&['+changes+'],to:'+target(c.to)+'}'
      })
      check(fallback,key+' 需要一个无条件可见的选项')
    }
    check(!(node.voice&&node.music),key+' 只有一条音轨')
    if(node.gallery!==undefined){
      const label=str(node.gallery,6,key);check(node.gallery.trim(),key+' 空画廊组名')
      if(!albums.has(label))albums.set(label,[])
      const items=albums.get(label)
      const scenesInNode=list(node.variants??[node.scene],key,32,1)
      for(const id of scenesInNode) {
        const i=index(scenes,id,key)
        if(id===scenesInNode[0])thumbs.add(i)
        items.push('Photo{at:'+n+',scene:'+i+'}')
      }
    }else check(node.variants===undefined,key+' variants 需要指定 gallery')
    let sound='Sound::Keep'
    if(node.voice!==undefined) {
      const name='common/voice/'+n+'.opus';assets[name]=node.voice;sound='Sound::Voice("'+name+'")'
    } else if(node.music!==undefined) sound=node.music===null?'Sound::Stop':'Sound::Midi(include_bytes!("'+n+'.mid"))'
    if(node.chapter)chapters.push('Chapter{pc:'+n+',hidden:'+!!node.hidden+',after_clear:'+!!node.afterClear+',chapter:'+str(node.chapter,8,key)+'}')
    if(choices.length)decisions.push('('+n+",&["+choices+'])')
    if(sound!=='Sound::Keep')sounds.push('('+n+','+sound+')')
    rows.push({key,scene,ms,transition,next,text:node.text,speaker:node.speaker??'',chapter:node.chapter,choice:choices.length>0})
  }
  const blocks=makeBlocks(rows)
  const maxRecord=rows.reduce((m,r)=>Math.max(m,Buffer.byteLength(r.key+r.speaker+r.text)),0)
  output.push('pub const MAX_RECORD:usize='+maxRecord+';')
  const longest=Math.max(...blocks.map(b=>b.data.length))
  const peak=Math.max(longest,9720,...sizes.map(({w,h})=>w*h+1024))
  output.push('pub static CHAPTERS:&[Chapter]=&['+chapters+'];',
    'pub static DECISIONS:&[(u16,&[Choice])]=&['+decisions+'];',
    'pub static SOUNDS:&[(u16,Sound)]=&['+sounds+'];',
    'pub const BLOCK_SIZE:usize='+longest+';', 'pub const SCRATCH:usize='+peak+';',
    'pub static BLOCKS:&[(u16,u16)]=&['+blocks.map(b=>'('+b.first+','+b.data.length+')')+'];')
  const reachable=new Set([entry]);for(const i of reachable)for(const j of edges[i])reachable.add(j)
  check(reachable.size===ids.length,'不可达节点 '+ids.filter((_,i)=>!reachable.has(i)).join(', '))
  output.push('pub static ALBUMS:&[Album]=&[')
  for(const [title,photos] of albums)output.push('Album{title:'+title+',photos:&['+photos+']},')
  output.push('];','pub static ROUTES:&[Route]=&[')
  for(const {pc,steps} of plans(p)){
    const name=str(p.nodes[ids[pc]].ending??('结局 '+(pc+1)),8,ids[pc])
    const rows=steps.map(s=>'('+s.pc+',['+s.vars+'],'+s.choice+')')
    output.push('Route{end:'+pc+',name:'+name+',steps:&['+rows+']},')
  }
  output.push('];'); return {source:output.join('\n'),memory,assets,thumbs,blocks,peak}

}

export async function generate(dir,out) {
  const p=JSON.parse(fs.readFileSync(path.join(dir,'story.json'),'utf8'))
  const sizes=[];fs.mkdirSync(out,{recursive:true});let bytes=0
  for(const name of names(p.images,'images',254)) {
    const {w,h,data}=await texture(local(dir,p.images[name],/\.png$/i));bytes+=data.length
    fs.writeFileSync(path.join(out,sizes.length+'.idx'),data);sizes.push({w,h})
  }
  const result=compile(p,sizes)
  const resource=(n,file)=>{result.assets['common/data/'+n+'.xres']=path.resolve(out,file)}
  for(let i=0;i<sizes.length;i++)resource(i,i+'.idx')
  result.blocks.forEach(({data},i)=>{
    const file='story-'+i+'.xres';fs.writeFileSync(path.join(out,file),data);resource(FIRST_BLOCK+i,file)
  })
  resource(254,'title.a8')
  const ctx=createCanvas(180,54).getContext('2d')
  const size=Math.min(40,Math.floor(171/[...p.title].length))
  ctx.font='600 '+size+'px "Noto Serif CJK SC","Source Han Serif SC","Songti SC","SimSun",serif'
  ctx.textAlign='center';ctx.textBaseline='middle';ctx.fillText(p.title,90,27,176)
  const mask=ctx.getImageData(0,0,180,54).data.filter((_,i)=>i%4===3)
  fs.writeFileSync(path.join(out,'title.a8'),mask);bytes+=mask.length
  // One small preview for each possible first unlocked scene. No full-size
  // textures have to be resident while the player browses the gallery.
  for(const i of result.thumbs){
    resource(256+i,'thumb'+i+'.idx')
    const s=Object.values(p.scenes)[i],canvas=createCanvas(44,46),ctx=canvas.getContext('2d')
    const image=id=>loadImage(fs.readFileSync(local(dir,p.images[id],/\.png$/i)))
    const w=s.panorama??212;ctx.scale(44/212,44/212);ctx.translate(0,-Math.max(30,(s.actors?.[0]?.y??30)+14))
    ctx.drawImage(await image(s.background),(212-w)/2,0,w,520)
    for(const a of s.actors??[]){const pic=await image(a.image),width=a.width??pic.width;ctx.drawImage(pic,a.x??0,a.y??0,width,width*pic.height/pic.width)}
    const {data}=await texture(canvas);bytes+=data.length;fs.writeFileSync(path.join(out,'thumb'+i+'.idx'),data)
  }
  for(const [key,f] of Object.entries(result.assets)) {
    if(!key.startsWith("common/voice/"))continue
    const file=local(dir,f,/\.opus$/i),data=fs.readFileSync(file),head=data.indexOf('OpusHead')
    check(data.subarray(0,4).toString()==='OggS'&&head>=0&&data[head+9]===1,'需要单声道 Ogg Opus '+f)
    result.assets[key]=file
  }
  Object.values(p.nodes).forEach(({music},i)=>{
    if(music===undefined||music===null)return
    const data=fs.readFileSync(local(dir,music,/\.mid$/i));bytes+=data.length
    check(data.length>=14&&data.length<=32768&&data.toString('ascii',0,4)==='MThd'&&!(data[12]&128),'需要 PPQN MIDI，最多 32 KiB')
    fs.writeFileSync(path.join(out,i+'.mid'),data)
  })
  check(result.peak+16*1024<result.memory*1024,'单张纹理超出内存预算，请缩图或调整 memory')
  fs.writeFileSync(path.join(out,'resources.json'),JSON.stringify(Object.fromEntries(Object.entries(result.assets).filter(([key])=>key.startsWith('common/data/')).map(([key,file])=>[path.basename(key,'.xres'),path.basename(file)]))))
  fs.writeFileSync(path.join(out,'story.rs'),result.source)
  console.log(p.title+' · '+Object.keys(p.nodes).length+' 节点 · '+sizes.length+' 张纹理 · '+result.blocks.length+' 个剧情块 · 资源 '+bytes+' B')
  return {...result,p}
}
