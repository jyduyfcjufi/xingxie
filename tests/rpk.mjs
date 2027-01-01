// Exercise the actual page after the Vela bundler has transformed the UX file.
import fs from 'node:fs'
import {attachReader} from '../src/resources.js'
import assert from 'node:assert/strict'
import {createRequire} from 'node:module'
import {runInNewContext} from 'node:vm'
const Zip=createRequire(new URL('../../KernSDK/package.json',import.meta.url))('adm-zip')
const zip=new Zip('dist/Stardust-Band11-4.100.211.rpk')
const manifest=JSON.parse(zip.readAsText('manifest.json'))
assert.ok(manifest.features.some(x=>x.name==='system.device'))
const source=zip.readAsText('pages/index/index.js')
for(const delayed of [true,false])for(const [product,version,shouldOpen] of [
  ['q66cn','0.0.0',true],['','0.0.0',true],['miwear.watch.q66cn','4.100.211',true],
  ['q66','4.100.179',false],['o66cn','0.0.0',false],
]){
  const exports={},mod={},loads=[];let reply
  const api={abi:()=>2,listen:()=>0,loadPackage:b=>{loads.push(new TextDecoder().decode(b));return -2}}
  const ctx={setTimeout,clearTimeout,setInterval,clearInterval,$app_require$:id=>({
    '@app-module/system.router':{},'@app-module/canopus.kern':api,
    '@app-module/system.device':{getInfo:({success})=>{reply=()=>success({screenWidth:212,screenHeight:520,product,osVersionName:version});if(!delayed)reply()}}
  }[id])}
  const boot=runInNewContext('('+source.replace(/^export default /,'')+'\n)',ctx)
  boot(ctx,ctx,ctx,exports);exports.entry(mod)
  const page=Object.assign({},mod.default,mod.default.data)
  page.onInit();page.onShow();if(delayed)reply();page.onDestroy()
  assert.deepEqual(loads,shouldOpen?[manifest.package+'/common/stardust.aot']:[],product+' '+version)
}
console.log('RPK · 10 个入口用例通过（模拟设备与 Kern 加载接口）')

// Check that the signed archive can serve every generated key via the page reader.
const files=JSON.parse(fs.readFileSync('build/resources.json'))
const handlers={},parts=[]
const release=attachReader({on:(k,f)=>handlers[k]=f,invoke:(name,b)=>{
  assert.equal(name,'feed');parts.push(Buffer.from(b).subarray(8))
}}, {readArrayBuffer({uri,position,length,success}){
  const bytes=zip.readFile(uri.slice(1));assert.ok(bytes,uri)
  success({buffer:bytes.subarray(position,position+length)})
}},err=>assert.fail(err))
for(const [key,file] of Object.entries(files)){
  const expected=fs.readFileSync('build/'+file),request=new ArrayBuffer(8),view=new DataView(request)
  view.setUint32(0,Number(key),true);view.setUint32(4,expected.length,true)
  parts.length=0;handlers.need(request)
  assert.ok(Buffer.concat(parts).equals(expected),file)
}
release()
console.log('RPK · 已核对 '+Object.keys(files).length+' 项分块资源路径和内容')
