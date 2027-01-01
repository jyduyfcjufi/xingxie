import fs from 'node:fs'
import {boot,createHost} from '../../KernSDK/sdk/js/preview.mjs'
import {load,sendResource} from './host.mjs'
import {createRequire} from 'node:module'
const {createCanvas,loadImage}=createRequire(new URL('../../KernSDK/package.json',import.meta.url))('@napi-rs/canvas')
const base64=file=>fs.readFileSync(file).toString('base64')

export async function preview(p){
  const file='build/stardust.wasm'
  const args={id:p.package,guest:base64(file),renderer:base64('../KernSDK/prebuilt/render.wasm')}
  const manifest=JSON.parse(fs.readFileSync('build/resources.json'))
  args.files=Object.fromEntries(Object.entries(manifest).map(([i,name])=>[i,base64('build/'+name)]))
  // Remain a single offline HTML file. Decode only the requested resource.
  const player=boot.toString().replace('guest,renderer,id','guest,renderer,id,files')
    .replace('const host=createHost','const requests=[];const host=createHost')
    .replace("if(name!=='save')", "if(name==='need')requests.push(data);if(name!=='save')")
    .replace("host.invoke('restore',new TextEncoder().encode(lines()))", "for(const line of lines().split('\\n'))if(line)host.invoke('restore',new TextEncoder().encode(line))")
    .replace('host.paint()', 'while(requests.length){const b=requests.shift(),n=new DataView(b.buffer,b.byteOffset).getUint32(0,true);sendResource(host,b,decode(files[n]));host.update()}host.paint()')
  const html=fs.readFileSync('tools/player.html','utf8')
    .replace('<!--host-->',()=>'<script>\n'+createHost.toString()+'\n'+sendResource.toString()+'\n'+player+'\nboot('+JSON.stringify(args)+')\n</script>')
    .replace('<!--license-->',()=>'<script type="text/plain" id="kern-license">'+fs.readFileSync('../KernSDK/LICENSE','utf8')+'</script>')
  fs.writeFileSync('dist/Stardust.html',html)
  const host=await load(file,{background:'#080e23',fontFile:process.env.STARDUST_FONT})
  const id=host.open(212,520),v=host.view(id)
  const wait=ms=>{for(let t=0;t<ms;t+=40)host.advance(40)}
  const shot=()=>{if(v.errors||v.closing||!v.opened) throw Error('Kern 渲染失败');return host.png(id)}
  const tap=(x,y)=>{host.touch(id,'down',x,y);host.advance(20);host.touch(id,'up',x,y);host.advance(20)}
  const menu=()=>{host.touch(id,'down',90,148);host.advance(20);host.touch(id,'move',90,230);host.advance(20);host.touch(id,'up',90,270);host.advance(20)}
  wait(1900);const screens=[shot()];tap(107,258);wait(3200);screens.push(shot());menu();wait(300);screens.push(shot());tap(51,238);wait(600);screens.push(shot());
  if(p.package==='com.xingxie.engine'&&p.nodes[p.entry].variants?.length>1){
    menu();tap(145,334);wait(300);screens.push(shot());tap(102,142);wait(2280);screens.push(shot());
    tap(20,188);tap(164,439);wait(2200);screens.push(shot());tap(161,441);tap(182,200);tap(182,200);wait(2220);screens.push(shot());
  }
  host.close(id)
  const canvas=createCanvas(968,screens.length===8?1130:580),ctx=canvas.getContext('2d');ctx.fillStyle='#e5dcca';ctx.fillRect(0,0,968,canvas.height)
  for(const [i,png] of screens.entries()){
    const x=28+i%4*234;ctx.save();if(i>=4)ctx.translate(0,550);ctx.beginPath();ctx.roundRect(x,30,212,520,106);ctx.strokeStyle='#b1a48d';ctx.lineWidth=4;ctx.stroke();ctx.clip();ctx.drawImage(await loadImage(png),x,30);ctx.restore()
  }
  fs.writeFileSync('dist/preview.png',canvas.toBuffer('image/png'))
  console.log('dist/Stardust.html · dist/preview.png · 212 × 520 · '+v.submits+' 帧')
}
