// The resident index contains one start PC and byte count per block. All
// ordinary node metadata, strings and jump targets live in the block itself.
export const BLOCK_LIMIT=6144
export const FIRST_BLOCK=512
export function makeBlocks(rows) {
  // Collapse deterministic runs once. No reading through intervening files
  // when the reader asks to jump to the next choice. Cycles stop at NONE.
  const none=65535,targets=new Int32Array(rows.length).fill(-1)
  for(let i=0;i<rows.length;i++) {
    if(targets[i]>=0)continue
    let pc=i,chain=[]
    while(pc!==none&&targets[pc]===-1&&!rows[pc].choice){
      targets[pc]=-2;chain.push(pc);pc=rows[pc].next
    }
    const dest=pc===none||targets[pc]===-2?none:rows[pc].choice?pc:targets[pc]
    if(pc!==none&&rows[pc].choice)targets[pc]=pc
    for(const n of chain)targets[n]=dest
  }
  let group=[],bytes=12,first=0
  const blocks=[]
  function flush(){
    const header=Buffer.alloc(12+2*group.length)
    header.write('XSB1');header.writeUInt16LE(first,4);header.writeUInt16LE(group.length,6)
    let at=header.length
    group.forEach((line,i)=>{header.writeUInt16LE(at,12+2*i);at+=line.length})
    const data=Buffer.concat([header,...group]);let sum=0
    for(const b of data.subarray(12))sum=(Math.imul(sum,31)+b)>>>0
    data.writeUInt32LE(sum,8);blocks.push({first,data});first+=group.length;group=[];bytes=12
  }
  rows.forEach(({key,scene,ms,transition,next,text,speaker,chapter},i)=>{
    const head=Buffer.alloc(10);head.writeUInt16LE(next);head.writeUInt16LE(targets[i],2);head.writeUInt16LE(ms,4)
    head[6]=scene;head[7]=transition;head[8]=Buffer.byteLength(key);head[9]=Buffer.byteLength(speaker)
    const line=Buffer.concat([head,Buffer.from(key+speaker+text)])
    if(group.length&&(group.length>=96||bytes+line.length+2>BLOCK_LIMIT||(chapter&&bytes>=2048)))flush()
    group.push(line);bytes+=line.length+2
  })
  if(group.length)flush()
  return blocks
}
