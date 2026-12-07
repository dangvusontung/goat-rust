// Debug log: shows exactly how grid positions get calculated/updated, tick by tick.
// Every phase recalculates the full team shape around the ball. The two players in
// the stat battle occupy the ball cell; off-ball players start from their attacking
// or defending home and shift one cell toward the ball to provide support/pressure.
const { initMatch, stepPossession, chooseShotAction } = require('./sim.js');

const seed = process.argv[2] ? parseInt(process.argv[2], 10) : 42;
const state = initMatch(seed, { nameA: 'Sông Lam FC', nameB: 'Thép Xanh United' });

function snapshot() {
  const rows = [];
  for (const t of state.teams) {
    for (const p of t.players) {
      rows.push({ team: t.idx, role: p.role, isYou: p.isYou, gx: p.gx, gy: p.gy });
    }
  }
  return rows;
}

function printTable(rows, label) {
  console.log(`\n--- ${label} ---`);
  console.log('team role  you  gx gy');
  for (const r of rows) {
    console.log(`${r.team}    ${r.role.padEnd(4)} ${r.isYou ? 'Y' : '.'}    ${r.gx}  ${r.gy}`);
  }
}

let prev = snapshot();
printTable(prev, 'KICKOFF — initial grid positions (Team A attacking, Team B defending)');

let step = 0;
while (!state.finished && step < 25) {
  const previousLogLength = state.log.length;
  if (state.awaitingDecision) {
    chooseShotAction(state, 'shoot');
  } else {
    stepPossession(state);
  }
  step++;
  const cur = snapshot();
  const changed = cur.filter((r, idx) => r.gx !== prev[idx].gx || r.gy !== prev[idx].gy);
  console.log(`\n--- STEP ${step} (match tick ${state.tick}) ---`);
  for (const line of state.log.slice(previousLogLength)) console.log(line);
  if (state.awaitingDecision) console.log('YOU decision — choosing shoot on the next step.');
  console.log(`  ball -> (gx=${state.ballX}, gy=${state.ballY}); ${changed.length}/22 players retargeted`);
  if (changed.length >= 15) {
    printTable(cur, 'FULL SHAPE UPDATE — homes shifted toward the ball');
  } else if (changed.length) {
    for (const r of changed) {
      console.log(`  moved: team${r.team} ${r.role}${r.isYou ? ' [YOU]' : ''} -> (gx=${r.gx}, gy=${r.gy})`);
    }
  } else {
    console.log('  (no position change this tick)');
  }
  prev = cur;
}
console.log(`\n(stopped after ${step} steps for readability — run headless-check.js for a full match)`);
