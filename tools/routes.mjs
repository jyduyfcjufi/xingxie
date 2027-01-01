// Breadth-first traversal over (node, variables), with the exact saturating
// arithmetic and visible-choice numbering used on the watch.
export function plans(p) {
  const ids=Object.keys(p.nodes),keys=Object.keys(p.vars??{}),seen=new Set(),queue=[],routes=[]
  const byId=new Map(ids.map((id,i)=>[id,i]))
  const add=(id,vars,prev,choice)=>{
    const key=id+' '+vars.join(',');if(seen.has(key))return
    if(seen.size>=Math.max(12000,ids.length*8))throw Error('引导路径状态过多，请约束累加循环')
    seen.add(key);queue.push({pc:byId.get(id),vars,prev,choice})
  }
  const initial=Array.from({length:8},(_,i)=>p.vars?.[keys[i]]??0)
  add(p.entry,initial,null,0)
  const test=(a,op,b)=>({'==':a===b,'!=':a!==b,'<':a<b,'<=':a<=b,'>':a>b,'>=':a>=b})[op]
  const ends=ids.filter(k=>p.nodes[k].end)
  for(let index=0;index<queue.length&&routes.length<ends.length;index++){
    const state=queue[index],{pc,vars}=state,node=p.nodes[ids[pc]]
    if(node.end){
      if(routes.some(r=>r.pc===pc))continue
      const steps=[]
      for(let cur=state;cur.prev;cur=cur.prev){const parent=cur.prev
        if(p.nodes[ids[parent.pc]].choices)steps.push({pc:parent.pc,vars:parent.vars,choice:cur.choice})
      }
      routes.push({pc,steps:steps.reverse()});continue
    }
    if(node.next){add(node.next,vars,state,0);continue}
    let visible=0
    for(const c of node.choices){
      if(c.when&&!test(vars[keys.indexOf(c.when[0])],c.when[1],c.when[2]))continue
      const values=vars.slice()
      for(const [k,n] of Object.entries(c.set??{}))values[keys.indexOf(k)]=n
      for(const [k,n] of Object.entries(c.add??{})){const i=keys.indexOf(k);values[i]=Math.max(-32768,Math.min(32767,values[i]+n))}
      add(c.to,values,state,visible++)
    }
  }
  if(routes.length!==ends.length)throw Error('存在从入口无法满足条件的结局')
  return routes.sort((a,b)=>a.pc-b.pc)
}
