// sim.js — throwaway prototype engine for the "grid possession-chain" match sim idea.
// Pure JS, no DOM deps, so it runs both in the browser (index.html) and headless (Node).
// NOT production code. Deliberately not fixed-point / not wired to the real Rust core —
// this only exists to validate whether the CONCEPT feels like a real match before we
// spend weeks building it for real in goat-match.

(function (root, factory) {
  if (typeof module === 'object' && module.exports) {
    module.exports = factory();
  } else {
    root.MatchSim = factory();
  }
})(typeof self !== 'undefined' ? self : this, function () {
  'use strict';

  const GRID_W = 10; // cols, x: 0 = Team A's own goal line, 9 = Team B's own goal line
  const GRID_H = 6;  // rows, y: 0..5 (touchline to touchline)
  const MAX_TICKS = 70; // ~ one abstracted "match" worth of possession chains

  function mulberry32(seed) {
    let s = seed >>> 0;
    return function () {
      s = (s + 0x6d2b79f5) | 0;
      let t = Math.imul(s ^ (s >>> 15), 1 | s);
      t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
      return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
    };
  }
  function randInt(rng, min, max) {
    return min + Math.floor(rng() * (max - min + 1));
  }
  function clamp(v, lo, hi) {
    return Math.max(lo, Math.min(hi, v));
  }
  function choice(rng, arr) {
    return arr[Math.floor(rng() * arr.length)];
  }

  const ROLES = ['GK', 'LB', 'CB1', 'CB2', 'RB', 'DM', 'CM', 'AM', 'LW', 'ST', 'RW'];

  const STAT_TEMPLATE = {
    GK: { pass: 50, tackle: 40, dribble: 30, finish: 20, gk: 70 },
    LB: { pass: 60, tackle: 65, dribble: 55, finish: 30, gk: 0 },
    CB1: { pass: 55, tackle: 75, dribble: 40, finish: 20, gk: 0 },
    CB2: { pass: 55, tackle: 75, dribble: 40, finish: 20, gk: 0 },
    RB: { pass: 60, tackle: 65, dribble: 55, finish: 30, gk: 0 },
    DM: { pass: 70, tackle: 70, dribble: 55, finish: 35, gk: 0 },
    CM: { pass: 75, tackle: 55, dribble: 65, finish: 45, gk: 0 },
    AM: { pass: 70, tackle: 40, dribble: 75, finish: 60, gk: 0 },
    LW: { pass: 55, tackle: 35, dribble: 78, finish: 65, gk: 0 },
    ST: { pass: 50, tackle: 30, dribble: 70, finish: 80, gk: 0 },
    RW: { pass: 55, tackle: 35, dribble: 78, finish: 65, gk: 0 },
  };

  // Team A's own coordinate space: x=0 is A's goal, x=9 is B's goal (A attacks +x).
  const DEFEND_HOME_A = {
    GK: [0, 2], LB: [1, 0], CB1: [1, 2], CB2: [1, 3], RB: [1, 5],
    DM: [2, 2], CM: [2, 3], AM: [3, 2],
    LW: [3, 0], ST: [4, 2], RW: [3, 5],
  };
  const ATTACK_HOME_A = {
    GK: [1, 2], LB: [3, 0], CB1: [3, 2], CB2: [3, 3], RB: [3, 5],
    DM: [4, 2], CM: [5, 3], AM: [6, 2],
    LW: [7, 0], ST: [8, 2], RW: [7, 5],
  };

  const FLANK_MAP = {
    L: { atk: 'LW', def: 'RB' },
    C: { atk: 'AM', def: 'DM' },
    R: { atk: 'RW', def: 'LB' },
  };

  function mkPlayer(rng, team, role, isYou) {
    const t = STAT_TEMPLATE[role];
    const jitter = () => randInt(rng, -8, 8);
    const stats = {
      pass: clamp(t.pass + jitter(), 1, 99),
      tackle: clamp(t.tackle + jitter(), 1, 99),
      dribble: clamp(t.dribble + jitter(), 1, 99),
      finish: clamp(t.finish + jitter(), 1, 99),
      gk: t.gk ? clamp(t.gk + jitter(), 1, 99) : 0,
    };
    if (isYou) {
      stats.dribble = clamp(stats.dribble + 10, 1, 99);
      stats.finish = clamp(stats.finish + 10, 1, 99);
    }
    return { team, role, isYou: !!isYou, stats, gx: 0, gy: 0 };
  }

  function homeFor(role, teamIdx, attacking) {
    const table = attacking ? ATTACK_HOME_A : DEFEND_HOME_A;
    const [x, y] = table[role];
    return teamIdx === 0 ? [x, y] : [GRID_W - 1 - x, y];
  }

  function applyHomes(state) {
    for (const t of state.teams) {
      const attacking = t.idx === state.possession;
      for (const p of t.players) {
        const [hx, hy] = homeFor(p.role, t.idx, attacking);
        p.gx = hx;
        p.gy = hy;
      }
    }
  }

  function applyShape(state, ballX, ballY, activePlayers) {
    const active = new Set(activePlayers || []);
    state.ballX = ballX;
    state.ballY = ballY;

    for (const team of state.teams) {
      const attacking = team.idx === state.possession;
      for (const player of team.players) {
        if (active.has(player)) continue;

        const [homeX, homeY] = homeFor(player.role, team.idx, attacking);
        const horizontalGap = ballX - homeX;
        const verticalGap = ballY - homeY;
        const horizontalShift = Math.abs(horizontalGap) >= 2 ? Math.sign(horizontalGap) : 0;
        const verticalShift = Math.abs(verticalGap) >= 2 ? Math.sign(verticalGap) : 0;

        player.gx = clamp(homeX + horizontalShift, 0, GRID_W - 1);
        player.gy = clamp(homeY + verticalShift, 0, GRID_H - 1);
      }
    }
  }

  function placeContest(state, ballX, ballY, attacker, defender) {
    applyShape(state, ballX, ballY, [attacker, defender]);
    attacker.gx = ballX;
    attacker.gy = ballY;
    defender.gx = ballX;
    defender.gy = ballY;
    // Who's actually "in the beat" right now — the renderer uses this to show
    // just these two (+ ball) instead of all 22 dots.
    state.contestA = attacker;
    state.contestB = defender;
  }

  function initMatch(seed, opts) {
    opts = opts || {};
    const rng = mulberry32(seed);
    const teams = [0, 1].map((idx) => ({
      idx,
      name: idx === 0 ? (opts.nameA || 'Team A') : (opts.nameB || 'Team B'),
      players: ROLES.map((role) =>
        mkPlayer(rng, idx, role, idx === 0 && role === 'ST' && opts.youRole !== false)
      ),
    }));
    const state = {
      seed,
      rng,
      teams,
      possession: 0, // Team A kicks off
      phase: 0, // 0 buildup, 1 creation, 2 shot
      ballZone: null,
      ballX: GRID_W / 2 - 0.5,
      ballY: GRID_H / 2 - 0.5,
      score: [0, 0],
      stats: { possessionTicks: [0, 0], shots: [0, 0], sot: [0, 0] },
      log: [],
      tick: 0,
      finished: false,
      awaitingDecision: false,
      pendingShooter: null,
      pendingAction: null,
      contestA: null,
      contestB: null,
    };
    applyHomes(state);
    return state;
  }

  function byRole(team, role) {
    return team.players.find((p) => p.role === role);
  }

  function battle(rng, attacker, defender, statA, statB) {
    const atkVal = attacker.stats[statA] + randInt(rng, 0, 20);
    const defVal = defender.stats[statB] + randInt(rng, 0, 20);
    return { success: atkVal > defVal, margin: atkVal - defVal };
  }

  function tag(p) {
    return p.isYou ? '🧑 YOU' : `${p.role}`;
  }

  function pushLog(state, line) {
    state.log.push(`[${state.tick}] ${line}`);
  }

  function flipPossession(state) {
    state.possession = 1 - state.possession;
    state.phase = 0;
    state.ballZone = null;
    state.shooter = null;
  }

  function stepPossession(state) {
    if (state.finished) return state;
    if (state.awaitingDecision) return state; // paused for a YOU decision — call chooseShotAction()
    const rng = state.rng;
    const atkTeam = state.teams[state.possession];
    const defTeam = state.teams[1 - state.possession];
    const resuming = state.phase === 2 && state.pendingShooter;
    if (!resuming) state.stats.possessionTicks[state.possession]++;

    if (state.phase === 0) {
      // Buildup: central midfield battle for control.
      const atkRole = choice(rng, ['DM', 'CM']);
      const defRole = choice(rng, ['DM', 'CM']);
      const attacker = byRole(atkTeam, atkRole);
      const defender = byRole(defTeam, defRole);
      const r = battle(rng, attacker, defender, 'pass', 'tackle');
      const bx = state.possession === 0 ? 4 : GRID_W - 5;
      placeContest(state, bx, 2, attacker, defender);
      if (r.success) {
        pushLog(state, `${atkTeam.name} build from the back — ${tag(attacker)} shrugs off ${tag(defender)} in midfield.`);
        state.phase = 1;
      } else {
        pushLog(state, `${defTeam.name} win it back — ${tag(defender)} cuts out ${tag(attacker)}'s pass in midfield.`);
        flipPossession(state);
      }
    } else if (state.phase === 1) {
      // Chance creation: pick a flank, attacker vs matching defender.
      if (!state.ballZone) state.ballZone = choice(rng, ['L', 'C', 'R']);
      const map = FLANK_MAP[state.ballZone];
      const attacker = byRole(atkTeam, map.atk);
      const defender = byRole(defTeam, map.def);
      const r = battle(rng, attacker, defender, 'dribble', 'tackle');
      const progressX = state.possession === 0 ? 7 : GRID_W - 8;
      const progressY = state.ballZone === 'L' ? 0 : state.ballZone === 'R' ? 5 : 2;
      placeContest(state, progressX, progressY, attacker, defender);
      if (r.success) {
        pushLog(state, `${tag(attacker)} beats ${tag(defender)} down the ${state.ballZone === 'C' ? 'middle' : state.ballZone === 'L' ? 'left' : 'right'} — chance is on!`);
        state.phase = 2;
        state.shooter = attacker;
      } else {
        pushLog(state, `${tag(defender)} shuts it down — ${tag(attacker)}'s move breaks up, ${defTeam.name} clear.`);
        flipPossession(state);
      }
    } else {
      // Shot: whoever created it shoots (mostly ST; occasionally the creator themself).
      if (!state.pendingShooter) {
        const shooter = state.shooter && rng() < 0.6 ? state.shooter : byRole(atkTeam, 'ST');
        state.pendingShooter = shooter;
        if (shooter.isYou && !state.pendingAction) {
          // Hand control to the player instead of auto-resolving — caller must
          // call chooseShotAction(state, 'shoot' | 'challenge' | 'pass') to continue.
          // Show the actual 1v1 the player is about to face while they decide.
          const cb = byRole(defTeam, 'CB1');
          const decisionX = state.possession === 0 ? 8 : GRID_W - 9;
          placeContest(state, decisionX, 2, shooter, cb);
          state.awaitingDecision = true;
          return state;
        }
      }
      let shooter = state.pendingShooter;
      const action = state.pendingAction || 'shoot';
      const gk = byRole(defTeam, 'GK');
      state.pendingShooter = null;
      state.pendingAction = null;

      let finishBonus = 0;
      let chanceGone = false;

      if (action === 'challenge') {
        // Explicit 1v1: dribble the named CB instead of an abstract risk %.
        const cb = byRole(defTeam, 'CB1');
        const atkVal = shooter.stats.dribble + randInt(rng, 0, 20);
        const defVal = cb.stats.tackle + randInt(rng, 0, 20);
        if (atkVal > defVal) {
          finishBonus = 16;
          pushLog(state, `${tag(shooter)} goes past ${tag(cb)} — clear sight of goal now!`);
        } else {
          chanceGone = true;
          pushLog(state, `${tag(cb)} times the tackle perfectly — ${tag(shooter)}'s chance is gone.`);
        }
      } else if (action === 'pass') {
        // Lay it off for the AM who made the run — they take the shot instead,
        // with their own stats (no personal YOU glory, but sometimes the smarter play).
        const mate = byRole(atkTeam, 'AM');
        pushLog(state, `${tag(shooter)} squares it across for ${tag(mate)}!`);
        shooter = mate;
      }

      if (chanceGone) {
        flipPossession(state);
      } else {
        state.stats.shots[state.possession]++;
        const shotX = state.possession === 0 ? 9 : 0;
        placeContest(state, shotX, 2, shooter, gk);
        const atkVal = shooter.stats.finish + finishBonus + randInt(rng, 0, 20);
        const defVal = gk.stats.gk + randInt(rng, 0, 20);
        const success = atkVal > defVal;
        const margin = atkVal - defVal;
        if (!success) {
          if (rng() < 0.55) {
            pushLog(state, `${tag(shooter)} shoots... WIDE! ${defTeam.name} breathe again.`);
          } else {
            pushLog(state, `${tag(shooter)} shoots but it's blocked — scrappy defending from ${defTeam.name}.`);
          }
        } else {
          state.stats.sot[state.possession]++;
          if (margin > 15) {
            state.score[state.possession]++;
            pushLog(state, `GOAL!! ${tag(shooter)} beats ${tag(gk)} — ${state.teams[0].name} ${state.score[0]} - ${state.score[1]} ${state.teams[1].name}!`);
          } else {
            pushLog(state, `${tag(shooter)} forces a save — ${tag(gk)} gets down well to keep it out.`);
          }
        }
        flipPossession(state);
      }
    }

    state.tick++;
    if (state.tick >= MAX_TICKS) state.finished = true;
    return state;
  }

  // Call this when state.awaitingDecision is true (YOU are shooting) to resume
  // the sim with the player's chosen action: 'shoot', 'challenge', or 'pass'.
  function chooseShotAction(state, action) {
    if (!state.awaitingDecision) return state;
    state.pendingAction = action;
    state.awaitingDecision = false;
    return stepPossession(state);
  }

  return { initMatch, stepPossession, chooseShotAction, GRID_W, GRID_H, MAX_TICKS };
});
