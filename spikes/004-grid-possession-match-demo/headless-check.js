// Headless run: no canvas, just prints the commentary transcript + final stats
// so we can sanity-check pacing/plausibility from a terminal before opening index.html.
const { initMatch, stepPossession, chooseShotAction, MAX_TICKS } = require('./sim.js');

const seed = process.argv[2] ? parseInt(process.argv[2], 10) : 42;
const action = process.argv[3] ?? 'shoot';
if (!['shoot', 'challenge', 'pass'].includes(action)) {
  console.error('Usage: node headless-check.js [seed] [shoot|challenge|pass]');
  process.exit(1);
}
const state = initMatch(seed, { nameA: 'Sông Lam FC', nameB: 'Thép Xanh United' });

// Apply the same selected action at every player decision for a reproducible run.
while (!state.finished) {
  stepPossession(state);
  if (state.awaitingDecision) chooseShotAction(state, action);
}

console.log(state.log.join('\n'));
console.log('\n--- FINAL ---');
console.log(`${state.teams[0].name} ${state.score[0]} - ${state.score[1]} ${state.teams[1].name}`);
const totalTicks = state.stats.possessionTicks[0] + state.stats.possessionTicks[1];
const possA = Math.round((state.stats.possessionTicks[0] / totalTicks) * 100);
console.log(`Possession: ${possA}% - ${100 - possA}%`);
console.log(`Shots: ${state.stats.shots[0]} (${state.stats.sot[0]} on target) - ${state.stats.shots[1]} (${state.stats.sot[1]} on target)`);
console.log(`Total phases resolved: ${MAX_TICKS}`);
