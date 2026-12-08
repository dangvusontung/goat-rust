// Compare whole-match 1 Hz tracking observations. Raw coordinates stay outside the repository.
import fs from 'node:fs';
import readline from 'node:readline';
const [tracking, events] = process.argv.slice(2);
const xml = fs.readFileSync(events,'utf8');
const attr = (text,key) => new RegExp('(?:^|\\s)'+key+'="([^"]+)"').exec(text)?.[1];
const byFrame=new Map();
let team=null,half=null;
const shots=[];
const passDelay=[];
let lastGain=null, leftTeam=null;
for(const event of xml.matchAll(/<Event\s([^>]*)>([\s\S]*?)<\/Event>/g)){
  const [_,desc,body]=event;
  const eventTime=Date.parse(attr(desc,'EventTime'));
  const kick=/<KickOff\s([^>]*)/.exec(body);
  if(kick && attr(kick[1],'GameSection')) {leftTeam=attr(kick[1],'TeamLeft');lastGain=null;}
  const shot=/<ShotAtGoal\s([^>]*)/.exec(body);
  if(shot) shots.push({n:Number(attr(desc,'CalculatedFrame')),team:attr(shot[1],'Team'),distance:Number(attr(shot[1],'DistanceToGoal')),player:attr(shot[1],'Player')});
  const tackle=/<TacklingGame\s([^>]*)/.exec(body);
  if(tackle && attr(tackle[1],'PossessionChange')==='true') lastGain={time:eventTime,team:attr(tackle[1],'WinnerTeam')};
  const pass=/<Play\s([^>]*)/.exec(body);
  if(pass && lastGain) {
    if(attr(pass[1],'Team')!==lastGain.team || attr(pass[1],'FromOpenPlay')!=='true') lastGain=null;
    else {
      // DFL angle is expressed in stadium coordinates; 0 degrees runs toward positive x.
      const angle=Number(attr(pass[1],'PlayAngle'))*Math.PI/180;
      const forward=Math.cos(angle)*(leftTeam===lastGain.team ? 1 : -1);
      if(forward>0.1) {const dt=(eventTime-lastGain.time)/1000;if(dt>=0 && dt<=30)passDelay.push(dt);lastGain=null;}
    }
  }
}
const shotFrames=new Set(shots.map(s=>s.n));
const exactShots=new Map();
const lineReader=readline.createInterface({input:fs.createReadStream(tracking),crlfDelay:Infinity});
let player=null;
for await (const line of lineReader) {
  if(line.startsWith('<FrameSet ')) {
    team=attr(line,'TeamId');half=attr(line,'GameSection');player=attr(line,'PersonId');continue;
  }
  if(!team?.startsWith('DFL-CLU') || !line.startsWith('<Frame ')) continue;
  const n=Number(attr(line,'N'));
  if(n%25!==0 && !shotFrames.has(n)) continue;
  const x=Number(attr(line,'X')), y=Number(attr(line,'Y'));
  if(shotFrames.has(n)) {
    if(!exactShots.has(n))exactShots.set(n,[]);
    exactShots.get(n).push({player,team,x,y});
  }
  if(n%25!==0)continue;
  const key=[half,team,n].join('/');
  let frame=byFrame.get(key);
  if(!frame){frame={n,half,team,x:[],y:[]};byFrame.set(key,frame);}
  frame.x.push(x);frame.y.push(y);
}
const sample = values => {
  const v=values.filter(Number.isFinite).sort((a,b)=>a-b);
  return v.length ? {n:v.length,mean:v.reduce((a,b)=>a+b,0)/v.length,p50:v[Math.floor((v.length-1)*.5)],p95:v[Math.floor((v.length-1)*.95)]}:null;
};
const width=[],depth=[],shift=[],nearest=[];
for(const f of byFrame.values()) {
  if(f.x.length!==11)continue;
  width.push(Math.max(...f.y)-Math.min(...f.y));depth.push(Math.max(...f.x)-Math.min(...f.x));
  const prev=byFrame.get([f.half,f.team,f.n-25].join('/'));
  if(prev?.x.length===11) {
    const mean=a=>a.reduce((x,y)=>x+y,0)/a.length;
    shift.push(Math.hypot(mean(f.x)-mean(prev.x),mean(f.y)-mean(prev.y)));
  }
}
for(const shot of shots){
  const players=exactShots.get(shot.n)??[];
  const shooter=players.find(p=>p.player===shot.player);
  if(shooter) nearest.push(Math.min(...players.filter(p=>p.team!==shot.team).map(p=>Math.hypot(p.x-shooter.x,p.y-shooter.y))));
}
console.log(JSON.stringify({width_m:sample(width),depth_m:sample(depth),centroid_shift_m_per_s:sample(shift),
  shot_distance_m:sample(shots.map(s=>s.distance)),shot_nearest_defender_m:sample(nearest),regain_to_forward_pass_s:sample(passDelay)},null,2));
