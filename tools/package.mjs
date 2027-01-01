import fs from 'node:fs'
import path from 'node:path'
import {createRequire} from 'node:module'
import {buildRpk,stageAot} from '../../KernSDK/tools/layout.mjs'
import {compileDevice} from '../../KernSDK/tools/packaging/aot.mjs'
const require=createRequire(new URL('../../KernSDK/package.json',import.meta.url))
const sdk='../KernSDK/'

// The standard Kern template doesn't declare system.device. Stage our single
// guarded page, then use the SDK's AOT checks, asset layout and signing logic.
export function pack({p,assets}) {
  compileDevice('build/stardust.wasm','build/stardust.aot')
  const version=JSON.parse(fs.readFileSync('package.json')).version
  const manifest={package:p.package,name:p.title,versionName:version,versionCode:7,
    minPlatformVersion:1000,icon:'/common/icon.png',deviceTypeList:['watch'],
    features:['system.router','system.file','system.storage','system.device','canopus.kern'].map(name=>({name})),
    config:{designWidth:'device-width',logLevel:'warn'},
    router:{entry:'pages/index',pages:{'pages/index':{component:'index',launchMode:'singleTask'}}}}
  const dir=fs.mkdtempSync(path.resolve('kern-rpk-')),src=dir+'/src/', common=src+'common/'
  try {
    fs.mkdirSync(src+'pages/index',{recursive:true});fs.mkdirSync(common+'voice',{recursive:true});fs.mkdirSync(common+'data',{recursive:true})
    fs.writeFileSync(dir+'/package.json',JSON.stringify({name:p.package,version,private:true}))
    fs.writeFileSync(src+'manifest.json',JSON.stringify(manifest))
    fs.writeFileSync(src+'app.ux',"<script>\nimport {shutdown} from './common/kern.js'\nexport default {onDestroy(){shutdown()}}\n</script>")
    fs.copyFileSync('src/index.ux',src+'pages/index/index.ux');fs.copyFileSync('src/device.js',common+'device.js')
    for(const file of ['kern.js','touch.js']) fs.copyFileSync(sdk+'sdk/js/'+file,common+file)
    fs.copyFileSync('src/resources.js',common+'resources.js')
    // Saved flags may exceed one invoke. Pass whole records only.
    const stage=fs.readFileSync(sdk+'tools/packaging/stage.js','utf8').replace("program.invoke('restore', encode(lines));", "for(const line of lines.split('\\n')) if(line) program.invoke('restore',encode(line));")
    fs.writeFileSync(common+'stage.js',stage)
    const aot=stageAot(src,'build/stardust.aot','common/stardust.aot')
    fs.writeFileSync(common+'config.js','export default '+JSON.stringify({package:p.package,aot,swipeBack:false,touch:false}))
    fs.copyFileSync('project/art/icon.png',common+'icon.png');fs.copyFileSync(sdk+'LICENSE',common+'NOTICE.txt')
    for(const [dest,file] of Object.entries(assets))fs.copyFileSync(file,src+dest)
    const output='dist/Stardust-Band11-4.100.211.rpk'
    buildRpk(require.resolve('aiot-toolkit/lib/bin.js'),dir,p.package,version,output)
    const Zip=require('adm-zip'),zip=new Zip(output)
    // AstroBox checks watch face metadata, including nested BIN files,
    // before checking the Vela quick app manifest.
    for(const {entryName} of zip.getEntries()){
      if(/(?:[.]bin|manifest[.]xml|description[.]xml)$/i.test(entryName))throw Error('资源名与表盘格式冲突 '+entryName)
    }
    for(const file of ['manifest-watch.json',aot,'manifest.json','common/icon.png',...Object.keys(assets)]){
      if(!zip.getEntry(file))throw Error('包内缺少 '+file)
    }
    if(!zip.readFile(aot).equals(fs.readFileSync('build/stardust.aot')))throw Error('包内 AOT 不一致')
    console.log(output+' · '+fs.statSync(output).size+' B')
  } finally {fs.rmSync(dir,{recursive:true,force:true})}
}
