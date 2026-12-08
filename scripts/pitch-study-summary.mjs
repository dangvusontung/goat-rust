// Input is the paired CSV emitted by the pitch_study example.
import fs from 'node:fs';
import {gunzipSync} from 'node:zlib';

const [file, expectedCount = '5000', firstSeed = '8388608'] = process.argv.slice(2);
const [header, ...lines] = (file.endsWith('.gz') ? gunzipSync(fs.readFileSync(file)).toString() : fs.readFileSync(file, 'utf8')).trim().split('\n');
const fields = header.split(',');
const fixtures = new Map();
for (const line of lines) {
  const values = line.split(',');
  if(values.length !== fields.length || values.slice(1).some(v=>!v.length || !Number.isFinite(Number(v)))) throw new Error('Malformed row');
  const row = Object.fromEntries(fields.map((key, i) => [key, i === 0 ? values[i] : Number(values[i])]));
  if (![0,1].includes(row.swapped) || ![0,1].includes(row.abandoned)) throw new Error('Invalid side or terminal state');
  if (!fixtures.has(row.fixture)) fixtures.set(row.fixture, new Map());
  const seeds = fixtures.get(row.fixture);
  if (!seeds.has(row.seed)) seeds.set(row.seed, []);
  const pair = seeds.get(row.seed);
  if (pair[row.swapped]) throw new Error('Duplicate side for seed ' + row.seed);
  pair[row.swapped] = row;
}
const required=['default75_60','equal75','strongStrong','strongWeak','high_press','deep_press','high_counter','deep_counter'];
if(fixtures.size !== required.length || required.some(name=>!fixtures.has(name))) throw new Error('Missing or unknown fixture');
let rng = 0xf023a;
function randomIndex(n) {
  rng ^= rng << 13;
  rng ^= rng >>> 17;
  rng ^= rng << 5;
  return Math.floor((rng >>> 0) / 4294967296 * n);
}
function interval(values) {
  const means = [];
  for (let b = 0; b < 4000; b++) {
    let sum = 0;
    for (let i=0; i<values.length; i++) sum += values[randomIndex(values.length)];
    means.push(sum / values.length);
  }
  means.sort((a,b)=>a-b);
  return [means[99], means[3900]];
}
const mean = values => values.reduce((a,b)=>a+b,0)/values.length;
const win = row => Number(row.goals_a > row.goals_b);
const draw = row => Number(row.goals_a === row.goals_b);
const loss = row => Number(row.goals_a < row.goals_b);
const paired = (pairs, fn) => pairs.map(pair => mean(pair.map(fn)));
const percent = n => (100*n).toFixed(2)+'%';
const fmtCI = (ci,fmt) => ci.map(fmt).join(' to ');
const summaries = new Map();
console.log('# GOAT 11v11 paired evaluation\n');
console.log('Each fixture uses '+expectedCount+' independent seeds. Each seed plays twice with sides exchanged. A seed enters W/D/L only if both matches finish. W/D/L is from the perspective of team A. Percentile intervals resample whole seed pairs with 4,000 deterministic bootstrap replicates.\n');
console.log('| Fixture | Abandoned matches | W/D/L | A win 95% CI | Draw 95% CI | B win 95% CI | Blue minus Red win rate, 95% CI |');
console.log('|---|---|---|---|---|---|---|');
for(const [name,seeds] of [...fixtures].sort()) {
  if(seeds.size!==Number(expectedCount) || [...seeds.keys()].some(seed=>!Number.isInteger(seed)||seed<Number(firstSeed)||seed>=Number(firstSeed)+Number(expectedCount))) throw new Error('Incomplete fixture '+name);
  let pairs=[...seeds].sort(([a],[b])=>a-b).map(([,pair])=>pair);
  if(pairs.some(pair=>!pair[0]||!pair[1])) throw new Error('Missing side');
  const abandoned=pairs.flat().filter(r=>r.abandoned).length;
  pairs=pairs.filter(pair=>pair.every(r=>!r.abandoned));
  const observations = [win,draw,loss].map(fn=>paired(pairs,fn));
  const counts=observations.map(vals=>Math.round(mean(vals)*pairs.length*2)).join('/');
  const ci=observations.map(vals=>fmtCI(interval(vals),percent));
  const kitDiff=paired(pairs,r=>(win(r)-loss(r))*(r.swapped ? -1 : 1));
  console.log('| '+[name,abandoned,counts,...ci,fmtCI(interval(kitDiff),percent)].join(' | ')+' |');
  summaries.set(name,{pairs,seeds,observations,kitDiff});
}
console.log('\n## Tactical comparisons\n');
console.log('Changes are mid-block with counter outlet minus high press for team B, paired by seed and side. PPM awards 3/1/0. Shots are deliberate attempts.\n');
console.log('| Opposing line | Δ points/match (95% CI) | Δ shots for (95% CI) | Δ shots against (95% CI) | Δ escapes (95% CI) | Δ behind-line chances (95% CI) |');
console.log('|---|---|---|---|---|---|');
for(const line of ['high','deep']) {
  const press=summaries.get(line+'_press').seeds;
  const counter=summaries.get(line+'_counter').seeds;
  const metrics=[r=>3*loss(r)+draw(r),r=>r.shots_b,r=>r.shots_a,r=>r.escapes_b,r=>r.behind_b];
  const changes=metrics.map(fn=>{
    const values=[...press.keys()].filter(seed=>[...press.get(seed),...counter.get(seed)].every(r=>!r.abandoned)).sort((a,b)=>a-b).map(seed=>
      mean(counter.get(seed).map((row,side)=>fn(row)-fn(press.get(seed)[side]))));
    return mean(values).toFixed(3)+' ('+fmtCI(interval(values),v=>v.toFixed(3))+')';
  });
  console.log('| '+[line,...changes].join(' | ')+' |');
}
console.log('\n## Action log size on the host\n');
const sizes=[...summaries.get('default75_60').seeds].sort(([a],[b])=>a-b).flatMap(([,pair])=>pair.map(r=>r.history_payload_bytes));
const first38=sizes.slice(0,38).reduce((a,b)=>a+b,0);
sizes.sort((a,b)=>a-b);
console.log('For 75/60, median '+sizes[Math.ceil(sizes.length*.5)-1]+' bytes, p95 '+sizes[Math.ceil(sizes.length*.95)-1]+' bytes and '+first38+' bytes for the first 38 matches in seed/side order. These are encoded action records on the host. Identity tables, report envelopes, filesystem allocation and on-device memory are outside this measurement. Bulk evaluation wrote CSV only.');

console.log('\n## Acceptance gates\n');
const ordinary=summaries.get('default75_60');
const dog=interval(ordinary.observations[2]);
const kit=interval(summaries.get('equal75').kitDiff);
console.log('The 75/60 favourite won '+percent(mean(ordinary.observations[0]))+' and the underdog won '+percent(mean(ordinary.observations[2]))+'. The underdog interval '+(dog[0]>=0.03 && dog[1]<=0.12?'passes':'misses')+' the proposed 3–12% band. The equal-strength kit difference interval '+(kit[0]>=-0.03 && kit[1]<=0.03?'passes':'misses')+' the ±3 percentage point gate.');
console.log('\n## Match characteristics\n');
console.log('Per completed match, team A / team B. Shot distance and nearest defender are shot-weighted means in metres. Escapes require a regained possession followed within five seconds by a completed pass advancing at least ten metres. Behind-line chances require a shot within ten seconds of a completed pass received beyond the release-time defensive line.\n');
console.log('| Fixture | Goals | Shots | On target | Corners | Completed passes | Regains | Counter goals | Yellow | Red | Shot distance | Nearest defender |');
console.log('|---|---|---|---|---|---|---|---|---|---|---|---|');
for(const [name,{pairs}] of summaries){
  const rows=pairs.flat();
  function side(metric,team){
    const sum=rows.reduce((acc,r)=>acc+r[metric+'_'+team],0);
    const n=metric.endsWith('_sum') ? rows.reduce((acc,r)=>acc+r['shots_'+team],0):rows.length;
    return (sum/n).toFixed(2);
  }
  console.log('| '+[name,...['goals','shots','on_target','corners','completed','regains','counter_goals','yellow','red','shot_distance_sum','pressure_sum'].map(metric=>side(metric,'a')+' / '+side(metric,'b'))].join(' | ')+' |');
}

const stress=summaries.get('strongWeak');
if(stress.observations[2].every(v=>v===0)) {
  const upper=1-Math.pow(0.05,1/stress.pairs.length);
  console.log('\nFor the 85/35 stress fixture, no completed pair contained an underdog victory. The percentile bootstrap therefore gives a degenerate interval. The one-sided exact 95% upper bound for an independent pair to contain at least one such win is '+percent(upper)+'. This also bounds the per-match win probability in completed pairs.');
}
