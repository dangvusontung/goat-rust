// One suspended Rust instance per session, including the separate training drill.
const pitchModule = new WebAssembly.Module(Uint8Array.from(atob(globalThis.pitchWasm), c => c.charCodeAt(0)))
const encoder = new TextEncoder(), decoder = new TextDecoder()
function match(seed, choice=null, answers=null) {
  const wasm = new WebAssembly.Instance(pitchModule).exports
  function request(value) {
    const input = encoder.encode(JSON.stringify(value))
    const ptr = wasm.buffer(input.length)
    new Uint8Array(wasm.memory.buffer, ptr, input.length).set(input)
    const length = wasm.request()
    const reply = JSON.parse(decoder.decode(new Uint8Array(wasm.memory.buffer, wasm.buffer(0), length)))
    if (reply.error) throw Error(reply.error)
    return reply
  }
  const bodies=[], frames=[], events=[], decisions=[]
  function append(batch) {
    if(batch.bodies)bodies.push(...batch.bodies)
    for (const frame of batch.frames) {
      frame.xy = Float32Array.from(frame.xy)
      frames.push(frame)
    }
    events.push(...batch.events)
    if (batch.decision) decisions.push(batch.decision)
  }
  function resume(pick) {
    if (pick == null) throw Error('Missing choice')
    const batch = request({pick})
    decisions.at(-1).pick = structuredClone(pick)
    append(batch)
  }
  append(request({seed:seed>>>0, interactive:!!answers, drill:choice ? choice==='run' : null}))
  for (const pick of answers || []) resume(pick)
  return {bodies, initial:seed, frames, events, decisions, ...(answers ? {
    resume, pointOptions:(x,y)=>request({point:{x,y}})
  } : {})}
}
if (typeof module !== 'undefined') module.exports = match
