// One asynchronous reader per Kern program. Preload at most one upcoming
// dialogue block, never the image collection. Nothing is served by a timer.
export function attachReader(program, file, failed) {
  let dead=false, cache=null, background=null, demand=null
  const params=data=>{const v=new DataView(data);return {id:v.getUint32(0,true),len:v.getUint32(4,true)}}
  const path=id=>'/common/data/'+id+'.xres'
  function read(id,offset,length,ok,error){
    let attempts=0
    const retry=()=>{if(!dead){if(++attempts<3)setTimeout(start,70*attempts);else error()}}
    function start(){
      if(dead)return
      try{file.readArrayBuffer({uri:path(id),position:offset,length,success:({buffer})=>{
        if(dead)return
        const b=buffer instanceof Uint8Array?buffer:new Uint8Array(buffer)
        if(b.byteLength===length)ok(b)
        else if(b.byteLength>=offset+length)ok(b.subarray(offset,offset+length))
        else retry()
      },fail:retry})}catch(_){retry()}
    }
    start()
  }
  function pump(){
    const task=demand
    if(!task||dead||background===task.id)return
    const {id,len,at}=task
    const size=Math.min(len-at,4096)
    function deliver(b){
      if(dead||demand!==task)return
      const msg=new Uint8Array(8+size),v=new DataView(msg.buffer)
      v.setUint32(0,id,true);v.setUint32(4,at,true);msg.set(b,8)
      let retries=0
      function send(){
        if(dead||demand!==task)return
        try{program.invoke('feed',msg.buffer)}catch(e){
          if(e.code===-11 && retries++<5){setTimeout(send,20);return}
          failed('资源传输失败 '+id);return
        }
        task.at+=size
        if(task.at===len){demand=null;if(cache&&cache.id===id)cache=null}
        else pump()
      }
      send()
    }
    if(cache&&cache.id===id&&cache.bytes.length===len)deliver(cache.bytes.subarray(at,at+size))
    else read(id,at,size,deliver,()=>failed('无法读取资源 '+id))
  }
  program.on('need',data=>{
    const request=params(data)
    demand={id:request.id,len:request.len,at:0}
    pump()
  })
  program.on('hint',data=>{
    const {id,len}=params(data)
    if(dead||demand||background!==null||id<512||len>6144||(cache&&cache.id===id))return
    background=id;cache=null
    const done=()=>{background=null;if(demand&&demand.id===id)pump()}
    read(id,0,len,bytes=>{cache={id,bytes};done()},done)
  })
  return ()=>{dead=true;demand=cache=null}
}
