import fs from 'node:fs'
import path from 'node:path'
import {load as kernLoad} from '../../KernSDK/tools/preview/host.mjs'

// The desktop host emulates the file bridge. No recursive WASM invocation
// during an emit: send the data only once the current frame has returned.
export function sendResource(host,request,bytes){
  const msg=new DataView(request.buffer,request.byteOffset,8)
  const id=msg.getUint32(0,true),len=msg.getUint32(4,true)
  if(!bytes||len!==bytes.length)throw Error('Missing or truncated resource '+id)
  for(let at=0;at<len;at+=4096){
    const part=bytes.subarray(at,at+4096),data=new Uint8Array(part.length+8)
    data.set(request.subarray(0,4));new DataView(data.buffer).setUint32(4,at,true);data.set(part,8)
    host.invoke('feed',data)
  }
}
export async function load(file,options={}){
  const host=await kernLoad(file,options),dir=path.dirname(file),manifest=JSON.parse(fs.readFileSync(path.join(dir,'resources.json')))
  let cursor=0,id
  const advance=host.advance,open=host.open
  host.open=(...args)=>(id=open(...args))
  host.advance=(...args)=>{
    advance(...args)
    let transfers=0
    while(cursor<host.emitted.length){
      const {name,data}=host.emitted[cursor++]
      if(name!=='need')continue
      if(++transfers>14)throw Error('Unbounded resource loop')
      const n=new DataView(data.buffer,data.byteOffset).getUint32(0,true)
      sendResource(host,data,fs.readFileSync(path.join(dir,manifest[n])))
      host.guest.kern_frame(id,0)
    }
  }
  return host
}
