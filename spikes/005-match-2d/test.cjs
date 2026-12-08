const assert = require('node:assert/strict')
require('./pitch-wasm.js')
const match=require('./adapter.js')
const run=match(52,'run'), drop=match(52,'drop')
assert.deepEqual(run.frames[0],drop.frames[0])
for(const [choice,game] of [['run',run],['drop',drop]]){
  assert.deepEqual(match(52,choice),game)
  assert.equal(game.frames.length,36)
  assert(game.frames.some(f=>f.owner===9))
}
for(const idx of [18,28])assert(run.frames[12].xy[idx]>drop.frames[12].xy[idx]+5)
assert(run.frames.some(f=>f.caption==='Lam · #10 dứt điểm'))
assert(run.frames.at(-1).caption.includes('cản phá'))
assert.equal(drop.frames.at(-1).owner,10)
assert.equal(match(42).frames.length,27001)
const g=match(42,null,[]), history=[], seen=new Set()
while(g.frames.length<27001){
 const d=g.decisions.at(-1)
 assert.equal(g.frames.length,d.k+1)
 assert.throws(()=>g.resume('pass9'))
 if(d.kind==='ball'){
   assert.equal(g.frames.at(-1).owner,9)
   if(d.options.includes('shoot'))assert(d.range<=35)
   assert(d.targets.every(t=>t.i<11&&t.i!==9&&t.m<=50))
 }
 const key=d.kind==='move'?'run':d.options.includes('shoot')?'shoot':
   history.length%4===0&&d.options.includes('forward')?'forward':d.options[0]
 if(!seen.has(d.kind)){
   const alt=match(42,null,history)
   assert.deepEqual(alt.frames,g.frames)
   alt.resume(d.options.find(x=>x!==key))
   g.resume(key)
   assert.notDeepEqual(alt.frames.slice(d.k+1,d.k+9),g.frames.slice(d.k+1,d.k+9))
 }else g.resume(key)
 seen.add(d.kind)
 history.push(key)
}
assert(history.includes('shoot')&&history.includes('forward')&&history.includes('run')&&history.some(x=>x.startsWith('pass')))
assert.deepEqual(match(42,null,history).frames,g.frames)
console.log(g.decisions[0].k,history.length,g.frames.at(-1).score)
const i=g.decisions.findIndex(d=>d.options.includes('lead8'))
assert(i>=0)
const compare=['pass8','lead8'].map(key=>match(42,null,[...history.slice(0,i),key]))
const k=g.decisions[i].k
assert.deepEqual(compare[0].frames[k],compare[1].frames[k])
assert.notDeepEqual(compare[0].frames[k+1].xy,compare[1].frames[k+1].xy)
const wallHistory=[]
const combo=match(44,null,wallHistory)
const before=combo.frames.length
combo.resume('wall6')
assert(combo.frames.slice(before).some(f=>f.caption.includes('trả một chạm')))
assert(combo.frames.at(-1).caption.includes('thành công'))
assert.equal(combo.decisions.at(-1).kind,'ball')
assert.deepEqual(match(44,null,wallHistory).frames,combo.frames.slice(0,before))
assert(match(42,null,['wall6']).frames.slice(178,190).some(f=>f.caption.includes('Cắt đường')))
const longShot=g.decisions.find(d=>Math.round(d.range)===28&&d.pick==='shoot')
assert(longShot)
assert(g.events.some(e=>e.k===longShot.k&&e.caption.includes('sút xa')))
for(const kind of ['ball','move']){
 const h=history.slice(0,g.decisions.findIndex(d=>d.kind===kind))
 const session=match(42,null,h),frame=session.frames.at(-1),d=session.decisions.at(-1)
 const options=session.pointOptions(frame.xy[12]+5,frame.xy[13])
 assert(options.length >= (kind==='ball'?2:1))
 assert.throws(()=>session.resume({...options[0],x:NaN}))
 for(const opt of options){
   const a=match(42,null,h)
   a.resume(opt)
   assert.deepEqual(a.frames,match(42,null,[...h,opt]).frames)
   assert.deepEqual(a.frames[d.k],frame)
 }
}
const restarts=new Set(['throw','free','penalty','corner','goalKick'])
const observed=new Set()
for(const seed of [42,43]){
 const game=match(seed)
 for(const {k,kind} of game.events.filter(e=>restarts.has(e.kind))){
   observed.add(kind)
   const f=game.frames[k], x=f.xy[44],y=f.xy[45]
   assert.equal(f.dead,40)
   if(kind==='corner'||kind==='throw')assert(y===0||y===68)
   if(kind==='penalty')assert([11,94].includes(x)&&y===34)
   if(kind==='goalKick')assert([5.5,99.5].includes(x)&&f.owner%11===0)
   if(k%13500<13460&&k<26960){
     assert.deepEqual(f.xy,game.frames[k+39].xy)
     assert.equal(game.frames[k+40].dead,0)
     assert.equal(game.frames[k+40].owner,null)
   }
 }
}
assert.deepEqual(observed,restarts)
assert(g.decisions.every(d=>!g.frames[d.k].dead))
