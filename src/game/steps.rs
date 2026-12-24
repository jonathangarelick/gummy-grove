//! Missions played as a chain of places, and what bears do as long as they have not noticed you: stand guard, walk a beat, gossip, answer the roll call.
use super::*;

/// `Bear::rank`: 0 for a guard, the place on the list for a bear in the row, and this for the one reading it.
pub const CHIEF: u8 = 255;
const L_GONE: [&str; 4] = ["HE POPPED?!", "WHAT WAS THAT?!", "UM. GUYS?", "WHERE DID HE GO?"];
/// Seconds you have from the moment a bear notices you: the shock, and then every letter of what he is about to say.
const SHOCK: f32 = 0.7;
const LETTER: f32 = 0.09;
pub fn patience(line: &str) -> f32 { SHOCK + LETTER * (line.len() + 1) as f32 }
const OUTRO: f32 = 6.0;

/// How far the reading of the list has got.
#[derive(Clone, Copy, Default)]
pub struct Roll { pub on: bool, pub at: usize, t: f32, beat: u8 }
/// Where a death takes you back to.
#[derive(Clone)]
pub struct Save { bears: Vec<Bear>, list: Vec<Debris>, got: bool, pos: Vec3, yaw: f32, step: usize, alarm: bool, talk: Vec<(usize, f32)>, guns: Vec<Gun>, gi: usize, score: u32, sugar: f32 }

impl Game {
    /// A place on the town plan as somewhere to stand: in the street, or on the roof of the house that is there.
    fn place(&self, at: At, roof: bool) -> Vec3 {
        let t = &self.world.town; let (i, j) = (at.0 as usize, at.1 as usize); let (u, v) = (at.0.fract(), at.1.fract());
        let p = t.p(i, j).lerp(t.p(i + 1, j), u).lerp(t.p(i, j + 1).lerp(t.p(i + 1, j + 1), u), v); let c = t.cell(i as i32, j as i32);
        let y = if roof { t.lots.get(c.lot as usize).map_or(c.y, |l| l.roof) + 0.2 } else { c.y + 1.0 };
        v3(p.x, self.world.floor_at(p.x, p.y, y), p.y)
    }
    fn station(&mut self, kind: Kind, at: Vec3, look: Vec3, beat: Vec3, rank: u8) {
        let mut b = Bear::new(kind, self.next_id); self.next_id += 1;
        b.pos = at; self.world.push_out(&mut b.pos, 0.5 * b.s, at.y, 1.7 * b.s); b.pos.y = self.world.floor_at(b.pos.x, b.pos.z, at.y + 0.3); b.last = b.pos;
        b.yaw = (look.x - at.x).atan2(look.z - at.z); b.home = b.yaw; b.beat = [beat, b.pos]; b.rank = rank; b.awake = false;
        self.bears.push(b);
    }
    /// Everybody where they are when you arrive.
    pub(super) fn garrison(&mut self, plan: &'static Plan) {
        let first = self.next_id;
        for p in plan.posts { let at = self.place(p.at, false); let (look, beat) = (self.place(p.look, false), p.beat.map_or(at, |b| self.place(b, false))); self.station(p.kind, at, look, beat, 0); }
        if let Some(par) = plan.parade {
            let (a, b, chief) = (self.place(par.row[0], false), self.place(par.row[1], false), self.place(par.chief, false)); let mid = (a + b) * 0.5; let n = par.names.len() as f32;
            for (k, x) in par.names.iter().enumerate() { if let Some(kind) = x.kind { let at = a.lerp(b, (x.slot as f32 + 0.5) / n); self.station(kind, at, at + chief - mid, at, k as u8 + 1); } }
            self.station(Kind::Sarge, chief, mid, chief, CHIEF);
        }
        let goals = plan.steps.iter().map(|s| self.place(s.at, s.roof)).collect();
        if let Some(run) = self.run.as_mut() { run.plan = Some(plan); run.goals = goals; run.first = first; run.seen.extend(self.bears.iter().map(|b| b.kind)); run.talk = vec![(0, 0.0); plan.talk.len()]; }
        self.radio_q.extend(plan.steps[0].radio);
        self.checkpoint();
    }
    /// Is anybody after you?
    pub fn hunted(&self) -> bool { self.bears.iter().any(|b| b.awake) }
    /// Nobody is, in a mission where that matters.
    pub(super) fn sneaking(&self) -> bool { self.run.as_ref().is_some_and(|r| r.plan.is_some()) && !self.hunted() }
    /// Where the marker points: the next place, or the list, wherever it ended up.
    pub fn goal(&self) -> Option<Vec3> {
        let run = self.run.as_ref().filter(|r| !r.done)?; let s = run.plan?.steps.get(run.step)?;
        if s.act == Do::Take { if let Some(d) = self.debris.iter().find(|d| d.loot == Some(Loot::List)) { return Some(d.pos); } }
        run.goals.get(run.step).copied()
    }
    /// The marker stands at the last corner of the way that you can see from here, or at the goal itself once that is in view.
    fn lead(&mut self, dt: f32) {
        let Some(g) = self.goal() else { self.lead = None; return }; self.world.nav.lead(g, dt);
        self.lead_t -= dt; if self.lead_t > 0.0 { return; } self.lead_t = 0.1;
        let (eye, pp) = (self.cam_pos, self.player.pos); let w = &self.world; let sees = |p: Vec3| w.seg_blocked(eye, p) < 0.0; let straight = (g + Vec3::Y * 1.2, g.distance(pp));
        let (mut to, mut hidden) = (straight, 0);
        if straight.1 > 45.0 || !sees(straight.0) {
            let Some((mut way, far)) = w.nav.ahead(pp, 45.0) else { if self.lead.is_none() { self.lead = Some(straight); } return }; // in mid-air: it stays where it was
            if let Some(k) = (1..way.len()).find(|&k| way[k].y - way[k - 1].y > 0.7) { way.truncate(k + 1); } // one climb at a time
            let n = way.len(); let roofed = (3..=5).contains(&n) && way[n - 1].y - way[n - 2].y > 0.7 && w.ceil_at(pp.x, pp.z, pp.y) < way[n - 1].y + 0.5; // a ceiling between you and the ledge: first to where one can climb
            to = (way[if roofed { n - 2 } else { n.min(5) - 1 }] + Vec3::Y * 1.2, far);
            for &p in way.iter().skip(4).step_by(2) { // as far as one can see and walk in a straight line
                let q = p + Vec3::Y * 1.2; if sees(q) && w.way_blocked(pp + Vec3::Y * 0.7, p + Vec3::Y * 0.7) < 0.0 { to.0 = q; hidden = 0; } else { hidden += 1; if hidden > 2 { break; } }
            }
        }
        self.lead = Some(match self.lead { Some((p, _)) if p.distance(to.0) < 30.0 => (p.lerp(to.0, 0.45), to.1), _ => to }); // it glides from one to the next
    }
    /// Everything there is to read or hear right now, for the test player's log.
    pub fn heard(&self) -> Vec<String> {
        let mut v: Vec<String> = self.bubbles.iter().filter(|u| self.bears.iter().any(|b| b.id == u.bear && b.tell < 0.0)).map(|u| format!("bear   {}", u.text)).collect();
        if self.radio.1 > 0.0 { v.push(format!("radio  {}", self.radio.0)); } if self.announce.2 < 1.5 { v.push(format!("sign   {}", self.announce.0)); }
        if let Some(s) = self.step() { v.push(format!("step   {}", s.label)); } if self.state == State::Dead { v.push("dead".into()); }
        v.extend(self.feed.iter().map(|f| format!("popped {}", f.0))); v.extend(self.bears.iter().filter(|b| b.tell >= 0.0 && !b.awake).map(|b| format!("notice {:?} at {:.0},{:.0},{:.0}: {}", b.kind, b.pos.x, b.pos.y, b.pos.z, b.line)));
        v
    }
    pub fn step(&self) -> Option<&'static Step> { let r = self.run.as_ref()?; r.plan?.steps.get(r.step) }
    /// How many of the row have been popped, and how many there were.
    fn parade(&self) -> (usize, usize) { let all = self.run.as_ref().and_then(|r| r.plan?.parade).map_or(0, |p| p.names.iter().filter(|n| n.kind.is_some()).count()); (all - self.bears.iter().filter(|b| b.rank > 0 && b.rank < CHIEF).count().min(all), all) }
    pub(super) fn step_text(&self) -> String {
        let (Some(s), (gone, all)) = (self.step(), self.parade()) else { return String::new() }; let n = self.bears.iter().filter(|b| b.awake).count();
        let how = if n > 0 { format!("{n} LOOKING FOR YOU") } else if s.act == Do::Roll { format!("{gone} OF {all}") } else if s.act == Do::Flee { "THEY ARE COMING".into() } else { "NOBODY KNOWS YOU ARE HERE".into() };
        let label = if s.act != Do::Roll { s.label } else if self.run.as_ref().is_some_and(|r| r.alarm) { "Pop them all" } else if gone == all { "Now the sergeant" } else { s.label }; format!("{} · {how}", label.trim_end_matches('.').to_uppercase())
    }

    // ───────────────────────── noticing you ─────────────────────────
    /// Everybody within earshot stops what they were doing and comes for you.
    pub(super) fn wake(&mut self, at: Vec3, r: f32) {
        let mut row = false;
        for b in &mut self.bears { if !b.awake && b.pos.distance(at) < r { b.awake = true; b.seen = true; b.cool_t = rr(0.6, 1.8); row |= b.rank > 0; } }
        if row { self.alarm(); }
    }
    /// The roll call is over, and not the way you wanted.
    fn alarm(&mut self) {
        for b in &mut self.bears { if b.rank > 0 && !b.awake { b.awake = true; b.seen = true; b.cool_t = rr(0.6, 1.8); } }
        let Some(run) = self.run.as_mut() else { return }; if run.alarm { return; }
        run.alarm = true; run.roll.on = false; let (gone, all) = self.parade(); let last = gone == all; // nobody left but the one with the list
        self.audio.whistle(); self.announce(if last { "HE NOTICED" } else { "THEY NOTICED" }, 0); self.radio_q.clear(); self.radio.1 = self.radio.1.min(0.3);
        self.radio_q.push(if last { "He noticed. He is also the last one there, Agent. Take your time." } else { "They noticed. New plan, Agent: all of them at once." });
    }
    /// Somebody popped. Whoever stood near him wonders. The row looks straight ahead, because that is an order.
    pub(super) fn missed(&mut self, gone: &Bear) {
        if gone.awake { return; }
        if gone.tell >= 0.0 { if let Some(u) = self.bubbles.iter_mut().find(|u| u.bear == gone.id) { u.text.push('-'); u.t = 1.0; } }
        for i in 0..self.bears.len() {
            let b = &self.bears[i]; if b.awake || b.tell >= 0.0 { continue; }
            let line = if gone.rank == CHIEF && b.rank > 0 { "SIR?!" } else if b.rank == 0 && b.pos.distance(gone.pos) < 9.0 && self.world.seg_blocked(b.pos + Vec3::Y * 1.5 * b.s, gone.pos + Vec3::Y) < 0.0 { pick(&L_GONE) } else { continue };
            self.bears[i].seen = true; self.bears[i].line = line;
        }
    }
    /// A bear who has not noticed anything. When he does, he has to finish his sentence before anybody else knows about it.
    pub(super) fn calm(&mut self, b: &mut Bear, dt: f32, dist: f32, to: Vec2) {
        let (far, telling, beat) = (b.beat[0] - b.pos, b.tell >= 0.0, b.beat[0] != b.beat[1]); let l = far.x.hypot(far.z);
        b.idle_t = (b.idle_t - dt).max(0.0); b.aim_t = (b.aim_t - dt).max(0.0);
        let walk = beat && l > 0.5 && !telling && b.idle_t <= 0.0;
        if walk {
            let (from, y) = (b.pos, b.pos.y); b.pos.x += far.x / l * 1.6 * dt; b.pos.z += far.z / l * 1.6 * dt;
            self.world.push_out(&mut b.pos, 0.5 * b.s, y, 1.7 * b.s); b.pos.y = self.world.floor_at(b.pos.x, b.pos.z, y);
            b.stuck = if from.distance(b.pos) < 0.5 * dt { b.stuck + dt } else { 0.0 };
        }
        if beat && !telling && b.idle_t <= 0.0 && (l <= 0.5 || b.stuck > 1.0) { b.beat.swap(0, 1); b.idle_t = rr(1.6, 2.8); b.stuck = 0.0; }
        let face = if telling { to.x.atan2(to.y) } else if walk { far.x.atan2(far.z) } else if beat { b.yaw } else { b.home };
        let da = face - b.yaw; b.yaw += da.sin().atan2(da.cos()) * (dt * 5.0).min(1.0);
        // eyes and ears
        let p = &self.player; let ahead = to.x * b.yaw.sin() + to.y * b.yaw.cos();
        let sees = b.los && ahead > 0.5 && dist < if b.rank == CHIEF { 5.0 } else if p.crouch { 12.0 } else { 24.0 };
        let hears = b.rank == 0 && (p.pos.y - b.pos.y).abs() < 3.0 && p.vel.x.hypot(p.vel.z) > 1.0 && dist < if self.sprint_k > 0.5 { 8.0 } else if p.crouch { 1.2 } else { 3.5 };
        if !telling && (sees || hears || b.seen) { b.tell = 0.0; if b.line.is_empty() { b.line = pick(&L_SPOT); } self.say(b, "", true); }
        if b.tell >= 0.0 {
            b.tell += dt; let n = ((b.tell - SHOCK) / LETTER).max(0.0) as usize;
            if let Some(u) = self.bubbles.iter_mut().find(|u| u.bear == b.id) { u.text = if n == 0 { "!".into() } else { b.line.chars().take(n).collect() }; u.t = u.t.min(0.5); }
            if b.tell > patience(b.line) { b.awake = true; b.seen = true; b.cool_t = rr(0.4, 1.0); if b.rank > 0 { self.alarm(); } else { self.announce("SPOTTED", 0); } self.wake(b.pos, 25.0); }
        }
        // guns down, heads up; the one with the list has his nose in it
        Self::animate(b, dt, walk, -0.95, false);
        if b.rank == CHIEF { b.arm_l = -0.3; b.head_x = if telling { 0.0 } else { 0.42 }; } else { b.head_x = 0.0; if !b.t.two { b.arm_l = 1.25 - 2.7 * (b.aim_t * 4.0).min(1.0); } }
    }

    // ───────────────────────── the roll call ─────────────────────────
    fn speak(&mut self, i: usize, text: &str) { let b = self.bears[i]; self.say(&b, text, true); self.bears[i].jv += 4.0; }
    fn turn(&mut self, at: usize, beat: u8) { if let Some(r) = self.run.as_mut() { r.roll = Roll { on: true, at, beat, t: if beat == 0 { 0.0 } else { r.roll.t } }; } }
    /// The sergeant reads his list. Whoever has answered will not be missed; a name nobody answers to makes him look up. All but one.
    fn roll_call(&mut self, dt: f32) {
        let Some((run, par)) = self.run.as_mut().and_then(|r| { let p = r.plan?.parade?; Some((r, p)) }) else { return }; if run.alarm { return; }
        let Some(ci) = self.bears.iter().position(|b| b.rank == CHIEF && !b.awake && b.tell < 0.0) else { return }; let n = par.names.len();
        if !run.roll.on { // he starts once there is somebody to hear it
            if run.plan.is_some_and(|p| p.steps[run.step].act == Do::Roll) || self.bears[ci].pos.distance(self.player.pos) < 26.0 { self.turn(n + 1, 0); self.speak(ci, "EYES FRONT! NO LOOKING AROUND!"); }
            return;
        }
        run.roll.t += dt; let (t, at, beat) = (run.roll.t, run.roll.at, run.roll.beat); let gone = self.parade().0 > 0;
        if at > n { if t > 3.0 { self.turn(0, 0); for b in &mut self.bears { b.ticked = false; } } return; }
        let Some(x) = par.names.get(at) else { // through with it
            if beat == 0 { self.turn(n, 1); self.speak(ci, if gone { "SO. ABOUT SATURDAY..." } else { "I LOST COUNT. FROM THE TOP!" }); }
            else if t > 2.2 { if gone { self.bears[ci].seen = true; self.bears[ci].line = "WHERE DID EVERYBODY GO?!"; } else { self.turn(n + 1, 0); } }
            return;
        };
        let gary = x.kind.is_none(); // nobody is supposed to answer to that one
        match (beat, self.bears.iter().position(|b| b.rank == at as u8 + 1)) {
            (0, _) => { self.turn(at, 1); self.speak(ci, &format!("{}?", x.name)); }
            (1, _) if gary => if t > 1.9 { self.turn(at, 2); self.speak(ci, "...GOOD. HE IS NOT HERE."); },
            (1, Some(i)) => if t > 0.95 { self.turn(at, 2); if self.bears[i].tell < 0.0 { self.speak(i, x.answer); self.bears[i].ticked = true; self.bears[i].aim_t = 0.9; self.audio.tick(); } },
            (1, None) => if t > 1.5 { self.turn(at, 3); self.speak(ci, &format!("...{}?", x.name)); },
            (2, _) => if t > if gary { 4.4 } else { 2.6 } { self.turn(at + 1, 0); },
            _ => if t > 2.9 { self.bears[ci].seen = true; self.bears[ci].line = "SOMEBODY IS MISSING!"; },
        }
    }
    /// Guards with time on their hands.
    fn gossip(&mut self, dt: f32) {
        let Some(run) = self.run.as_mut() else { return }; let Some(plan) = run.plan else { return };
        for (k, t) in plan.talk.iter().enumerate() {
            let (line, wait) = run.talk[k]; if line > t.say.len() { continue; }
            let who = t.who.map(|w| self.bears.iter().position(|b| b.id == run.first + w as u32 && !b.awake && b.tell < 0.0));
            let [Some(a), Some(b)] = who else { if line > 0 { run.talk[k].0 = usize::MAX; } continue }; // somebody interrupted them
            if line == 0 && self.bears[a].pos.distance(self.player.pos) > 45.0 { continue; } // early enough that you catch most of it on your way up
            if wait > 0.0 { run.talk[k].1 -= dt; continue; }
            run.talk[k] = (line + 1, 2.2);
            if line == t.say.len() { self.radio_q.push(t.radio); } else { self.speak(if line % 2 == 0 { a } else { b }, t.say[line]); }
            return;
        }
    }

    // ───────────────────────── one place after another ─────────────────────────
    /// Can you look down on the whole row and on the one with the list from where you stand?
    fn overlook(&self) -> bool {
        let (Some(p), eye) = (self.run.as_ref().and_then(|r| r.plan?.parade), self.cam_pos) else { return false }; let on = self.run.as_ref().is_some_and(|r| r.roll.on);
        let see = |&at: &At| { let q = self.place(at, false); (on || eye.y > q.y + 4.0) && q.distance(eye) < 45.0 && self.world.seg_blocked(eye, q + Vec3::Y * 1.2) < 0.0 }; let all = [p.row[0], p.row[1], p.chief];
        self.player.on_ground && if on { all.iter().any(see) } else { all.iter().all(see) } // once he has begun to read, the edge of the pitch will do
    }
    pub(super) fn update_steps(&mut self, dt: f32) {
        self.gossip(dt); self.roll_call(dt); self.lead(dt); let view = self.step().is_some_and(|s| s.roof) && self.overlook();
        let (pp, left) = (self.player.pos, self.bears.iter().any(|b| b.rank > 0)); let awake = self.bears.iter().filter(|b| b.awake).count();
        let Some(run) = self.run.as_mut() else { return }; let Some(plan) = run.plan else { return };
        if let Some(i) = plan.steps.iter().position(|s| s.act == Do::Roll) { if run.step < i && (run.alarm || !left) { run.step = i; } } // no point in sneaking up on them now
        let (s, g) = (&plan.steps[run.step], run.goals[run.step]);
        let past = s.act == Do::Reach && !s.roof && self.player.on_ground && pp.y > g.y + 1.4 && (run.step == 0 || run.goals.get(run.step + 1).is_some_and(|q| pp.distance(*q) < 40.0)); // there is more than one way up the hill
        let near = view || past || (pp.x - g.x).hypot(pp.z - g.z) < s.r && (pp.y - g.y).abs() < 1.6 && self.player.on_ground; // any roof with a view will do
        if s.act == Do::Flee {
            run.spawn_t -= dt;
            if run.spawn_t <= 0.0 && awake < plan.chase.0 && run.spawned < plan.chase.1 { run.spawn_t = if run.spawned < 3 { 0.1 } else { rr(1.0, 2.2) }; run.spawned += 1; let k = weighted(plan.chase.2); self.spawn_bear(k, None, false); return; }
        }
        let done = match s.act { Do::Reach | Do::Flee => near, Do::Roll => !left, Do::Take => run.list, Do::Wait(t, far) => { run.hold += dt; run.hold > t || run.goals[run.step - 1].distance(pp) > far && self.radio_q.is_empty() && self.radio.1 < 2.0 } }; // not before HQ has read it out
        if !done { return; }
        if s.act == Do::Take { run.goals[run.step] = pp; } // he may have come a long way after you
        run.step += 1; run.hold = 0.0;
        let Some(s) = plan.steps.get(run.step) else { self.complete(); return };
        if s.act == Do::Flee { run.spawn_t = 0.8; run.spawned = 0; }
        self.radio_q.clear(); if s.act != Do::Reach { self.radio.1 = self.radio.1.min(0.3); } self.radio_q.extend(s.radio); // on the way there HQ may finish a sentence
        if s.act == Do::Flee { self.audio.whistle(); self.announce("NOW THEY KNOW", 0); self.wake(pp, 1e4); self.note = self.note.min(0.4); } else { self.audio.next(); }
        self.lead_t = 0.0; self.checkpoint();
    }
    fn checkpoint(&mut self) {
        let p = &self.player; let Some(run) = self.run.as_mut() else { return };
        run.save = Some(Save { bears: self.bears.clone(), list: self.debris.iter().filter(|d| d.loot == Some(Loot::List)).copied().collect(), got: run.list, pos: p.pos, yaw: p.yaw, step: run.step, alarm: run.alarm, talk: run.talk.clone(), guns: self.guns.clone(), gi: self.gi, score: self.score, sugar: p.sugar });
    }
    /// Chewed up: back to where the last step was done, with the bears that were left then.
    pub(super) fn reload_step(&mut self) -> bool {
        let Some(s) = self.run.as_ref().and_then(|r| r.save.clone()) else { return false };
        let steps = self.run.as_ref().and_then(|r| r.plan).map_or(&[][..], |p| p.steps);
        self.clear_all();
        self.bears = s.bears; self.debris = s.list; self.guns = s.guns; for g in &mut self.guns { if g.loot.is_none() { g.ammo = g.clip; } } self.gi = s.gi; self.score = s.score; self.combo = 0;
        self.player.pos = s.pos; self.player.vel = Vec3::ZERO; self.player.yaw = s.yaw; self.player.pitch = 0.0; self.player.hp = self.m.max_hp; self.player.armor = 0.0; self.player.sugar = s.sugar; self.player.rush = 0.0; self.player.on_ground = true; self.player.iframes = 1.0;
        self.mantle = None; self.slide_t = 0.0; self.melee_t = 0.0; self.reload_t = 0.0; self.sw_t = 0.45; self.sw_to = None; self.trauma = 0.0; self.hurt_flash = 0.0; self.slow_t = 0.0; self.hitstop = 0.0; self.safe = s.pos; self.hp_ghost = 1.0;
        self.world.nav.seek_now(s.pos, false);
        for i in 0..self.bears.len() { // whoever was after you then starts from somewhere else
            let mut b = self.bears[i]; b.tell = -1.0; b.line = ""; b.fsm = Fsm::Idle; b.has_token = false; b.cool_t = rr(0.8, 1.8); b.los = false;
            if b.awake { b.pos = self.spawn_spot(b.kind); b.last = b.pos; b.spawn = 0.0; b.way = None; } else { b.seen = false; }
            self.bears[i] = b;
        }
        if let Some(r) = self.run.as_mut() { r.step = s.step; r.hold = 0.0; r.alarm = s.alarm; r.talk = s.talk; r.roll = Roll::default(); r.list = s.got; r.spawned = 0; r.spawn_t = 1.5; r.tries += 1; }
        self.state = State::Playing; self.cut = true; self.note = 0.0; self.lead = None; self.show_card("One more time", steps[s.step].label, ""); self.radio_q.extend(steps[s.step].radio); if matches!(steps[s.step].act, Do::Wait(..)) { self.note = 13.0; } self.audio.music(0.2); self.audio.muffle(false); self.muffled = false;
        true
    }
    /// Is this one of those missions, and are you on your way out?
    pub fn leaving(&self) -> bool { self.run.as_ref().is_some_and(|r| r.done && r.plan.is_some()) }
    /// Got away with it: they are left standing on the ramp.
    pub(super) fn get_away(&mut self) {
        let Some(r) = self.run.as_mut() else { return }; r.end_t = OUTRO; let Some(plan) = r.plan else { return };
        self.radio_q.clear(); self.radio.1 = self.radio.1.min(0.3); self.radio_q.push(plan.bye.1); let pp = self.player.pos;
        if let Some(b) = self.bears.iter().min_by(|a, b| a.pos.distance(pp).total_cmp(&b.pos.distance(pp))).copied() { self.say(&b, plan.bye.0, true); }
        self.audio.dive();
    }
    /// Back into the bay the way you came.
    pub(super) fn update_outro(&mut self, rdt: f32) {
        let t = self.run.as_ref().map_or(1.0, |r| (1.0 - r.end_t / OUTRO).clamp(0.0, 1.0)); let p = &mut self.player;
        let back = self.bears.iter().min_by(|a, b| a.pos.distance(p.pos).total_cmp(&b.pos.distance(p.pos))).filter(|_| t < 0.36).map_or(PI, |b| (p.pos.x - b.pos.x).atan2(p.pos.z - b.pos.z)); // one look back at whoever is shouting after you
        let a = back - p.yaw; p.yaw += a.sin().atan2(a.cos()) * (rdt * 3.5).min(1.0); p.pitch = damp(p.pitch, -0.04, 3.0, rdt);
        let k = t * t * (1.6 - 0.6 * t); let z = lerp(p.pos.z, ARENA_R + 34.0, k); let gy = if z > ARENA_R { (-(z - ARENA_R) * 0.205).max(-3.2) } else { 0.0 };
        let was = self.cam_pos.y < WATER_Y; let sway = (self.clock * 0.9).sin();
        self.cam_pos = v3(lerp(p.pos.x, 0.0, k), gy + lerp(p.h, 0.5, (k * 2.2).min(1.0)), z); self.cam_rot = v3(p.pitch, p.yaw, sway * 0.03 * k); self.fov = damp(self.fov, 75.0, 4.0, rdt);
        if !was && self.cam_pos.y < WATER_Y { self.audio.splash(); self.trauma = 0.25; }
        if self.cam_pos.y < WATER_Y && chance(0.5) { let c = self.cam_pos; self.smoke(c + v3(rr(-0.6, 0.6), -0.5, rr(0.5, 2.5)), v3(rr(-0.2, 0.2), rr(0.6, 1.4), rr(-0.2, 0.2)), rr(0.03, 0.07), 1.2, 0xcfeff5); }
        let dip = ((z - ARENA_R - 2.0) / 5.0).min(1.0); // the scooter is waiting at the bottom of the ramp
        if dip > 0.0 { let m = Mat4::from_translation(self.cam_pos + v3(0.0, lerp(-1.3, -0.42, dip), 0.95)); self.draws.push(Draw { mesh: self.ids.scooter, inst: Inst::new(m) }); }
    }
}
pub(super) fn weighted(mix: Mix) -> Kind { let n: u32 = mix.iter().map(|m| m.1).sum(); let mut r = rnd() * n as f32; for &(k, c) in mix { r -= c as f32; if r < 0.0 { return k; } } mix[0].0 }
