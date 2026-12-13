//! Reinforcement learning with neural networks: user-written environments
//! (`rl_env`), `dqn`, `ppo`, `reinforce` and `rl_evaluate`.
//!
//! Environments are ordinary Qu functions; the networks are `sequential`
//! models run on the native layer engine (`nn.rs`). Actions are discrete.

use super::*;
use crate::nn::{self, Layer, Params};

pub(crate) const NAMES: &[&str] = &["dqn", "ppo", "reinforce", "rl_env", "rl_evaluate"];

/// Model kinds `predict` answers with a greedy action.
pub(crate) fn is_agent(kind: &str) -> bool {
    matches!(kind, "dqn" | "ppo" | "reinforce")
}

fn num(v: f64) -> Value {
    Value::Num(v)
}

fn vector(v: Vec<f64>) -> Value {
    Value::Vec(Arc::new(v))
}

// ------------------------------------------------------------ environments

/// A `gridworld_env` or an `rl_env`.
pub(crate) struct Env {
    model: Arc<ModelHandle>,
    pub actions: usize,
}

impl Env {
    pub(crate) fn new(v: &Value, who: &str) -> R<Env> {
        let model = match v {
            Value::Model(m) if m.kind == "rl_env" || m.kind == "gridworld_env" => m.clone(),
            other => return e(format!("{who}: the first argument must be an rl_env or a gridworld_env, found {}", other.type_name())),
        };
        let actions = model.field("n_actions").and_then(|v| v.as_num().ok()).unwrap_or(0.0) as usize;
        Ok(Env { model, actions })
    }

    fn grid(&self) -> bool {
        self.model.kind == "gridworld_env"
    }

    pub(crate) fn reset(&self, interp: &mut Interp) -> R<Value> {
        if self.grid() {
            return Ok(self.model.field("start").cloned().unwrap_or(Value::Num(0.0)));
        }
        let f = self.model.field("reset").cloned().unwrap_or(Value::Nothing);
        interp.call_fn_args(&f, Vec::new())
    }

    /// `(next_state, reward, done)`.
    pub(crate) fn step(&self, interp: &mut Interp, state: &Value, action: usize) -> R<(Value, f64, bool)> {
        if self.grid() {
            let s = state.as_index().map_err(|msg| EvalError { msg })?;
            let (next, reward, done) = gridworld_transition(&self.model, s, action as i64)?;
            return Ok((num(next as f64), reward, done));
        }
        let f = self.model.field("step").cloned().unwrap_or(Value::Nothing);
        let out = interp.call_fn_args(&f, vec![state.clone(), num(action as f64)])?;
        let parts = match &out {
            Value::List(l) if l.len() == 3 => Some((l[0].clone(), l[1].clone(), l[2].clone())),
            Value::Record(r) => {
                let get = |key: &str| r.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone());
                match (get("next_state").or_else(|| get("state")), get("reward"), get("done")) {
                    (Some(s), Some(rw), Some(d)) => Some((s, rw, d)),
                    _ => None,
                }
            }
            _ => None,
        };
        let Some((next, reward, done)) = parts else {
            return e("rl_env: the step function must return (next_state, reward, done)");
        };
        let reward = reward.as_num().map_err(|msg| EvalError { msg })?;
        if !reward.is_finite() {
            return e(format!("rl_env: the step function returned a reward of {reward}"));
        }
        let done = match done {
            Value::Bool(b) => b,
            other => other.as_num().map_err(|msg| EvalError { msg })? != 0.0,
        };
        Ok((next, reward, done))
    }
}

/// Turns states into network inputs; kept with a trained agent.
#[derive(Clone)]
struct Observer {
    /// One-hot width for gridworld states.
    states: Option<usize>,
    function: Option<Value>,
}

impl Observer {
    fn of_env(env: &Env) -> Observer {
        Observer {
            states: if env.grid() { env.model.field("n_states").and_then(|v| v.as_num().ok()).map(|v| v as usize) } else { None },
            function: env.model.field("observe").cloned(),
        }
    }

    fn of_agent(m: &ModelHandle) -> Observer {
        Observer { states: m.field("n_states").and_then(|v| v.as_num().ok()).map(|v| v as usize), function: m.field("observe").cloned() }
    }

    fn see(&self, interp: &mut Interp, state: &Value) -> R<Vec<f64>> {
        if let Some(n) = self.states {
            let s = state.as_index().map_err(|msg| EvalError { msg })?;
            if s >= n {
                return e(format!("state {s} is out of range (0..{})", n - 1));
            }
            let mut v = vec![0.0; n];
            v[s] = 1.0;
            return Ok(v);
        }
        let seen = match &self.function {
            Some(f) => interp.call_fn_args(f, vec![state.clone()])?,
            None => state.clone(),
        };
        let v = match &seen {
            Value::List(l) => l.iter().map(|x| x.as_num().map_err(|msg| EvalError { msg })).collect::<R<Vec<_>>>()?,
            Value::Bool(b) => vec![*b as u8 as f64],
            other => nn_bridge::row_major(other)?.2,
        };
        if v.is_empty() || v.iter().any(|x| !x.is_finite()) {
            return e("rl_env: a state must be a number or a vector of finite numbers (use observe= for anything else)");
        }
        Ok(v)
    }
}

// ----------------------------------------------------------------- network

struct Net {
    model: Arc<ModelHandle>,
    layers: Vec<Layer>,
    params: Vec<Params>,
    // Adam moments and step count.
    m: Vec<nn::Grads>,
    v: Vec<nn::Grads>,
    t: i32,
    /// A newer rule from `optim.rs` (with its own learning rate) in place of Adam.
    rule: Option<(optim::Rule, f64)>,
    slots: HashMap<(usize, &'static str), Vec<Vec<f64>>>,
}

impl Net {
    /// Uses the caller's `sequential` model, or builds a two-hidden-layer one.
    fn new(interp: &mut Interp, given: Option<Value>, inputs: usize, outputs: usize, hidden: usize, act: &str, who: &str) -> R<Net> {
        let value = match given {
            Some(v) => v,
            None => {
                let specs = [nn_bridge::dense_spec(hidden, act), nn_bridge::dense_spec(hidden, act), nn_bridge::dense_spec(outputs, "none")];
                nn_bridge::model(interp, &specs, &[inputs], None)?
            }
        };
        let Value::Model(model) = value else { return e(format!("{who}: net= must be a sequential model")) };
        if model.kind != "sequential" {
            return e(format!("{who}: net= must be a sequential model, found `{}`", model.kind));
        }
        let (layers, params) = nn_bridge::native(&model, inputs)?;
        let have = layers.last().map(|l| nn::size(&l.output)).unwrap_or(0);
        if have != outputs {
            return e(format!("{who}: the network has {have} outputs but needs {outputs}"));
        }
        let zero: Vec<nn::Grads> = params.iter().map(nn::zero_grads).collect();
        Ok(Net { model, layers, params, m: zero.clone(), v: zero, t: 0, rule: None, slots: HashMap::new() })
    }

    fn run(&self, x: &[f64], n: usize) -> nn::Pass {
        nn::forward(&self.layers, &self.params, x, n, false, &mut || 1.0)
    }

    /// `optimizer=lion(...)` and the like; anything else keeps Adam at `lr=`.
    fn choose(&mut self, optimizer: &Option<Value>, who: &str) -> R<()> {
        match optimizer {
            None => {}
            Some(Value::Model(m)) if m.kind == "adam" => {
                self.rule = None;
            }
            Some(Value::Model(m)) => match optim::Rule::from_spec(m) {
                Some(r) => self.rule = Some(r),
                None => return e(format!("{who}: optimizer= must be adam(...), lion(...), radam(...), adabelief(...), lamb(...), ademamix(...) or muon(...)")),
            },
            Some(_) => return e(format!("{who}: optimizer= must be an optimizer such as lion(lr=0.0003)")),
        }
        Ok(())
    }

    /// One Adam step down `dout = d loss / d output`, gradient norm clipped.
    fn learn(&mut self, pass: &nn::Pass, dout: &[f64], n: usize, lr: f64, clip: f64) {
        let (grads, _) = nn::backward(&self.layers, &self.params, pass, dout, n);
        let norm = grads.iter().flat_map(|g| g.values()).flatten().map(|v| v * v).sum::<f64>().sqrt();
        let scale = if norm > clip { clip / norm } else { 1.0 };
        self.t += 1;
        if let Some((rule, rule_lr)) = self.rule {
            for (i, g) in grads.into_iter().enumerate() {
                for (key, g) in g {
                    let param = self.params[i].get_mut(key).unwrap();
                    let (rows, cols) = (param.rows, param.cols);
                    let g: Vec<f64> = g.iter().map(|v| v * scale).collect();
                    let slots = self.slots.entry((i, key)).or_default();
                    optim::step(rule, slots, &mut param.v, &g, rows, cols, rule_lr, self.t);
                }
            }
            return;
        }
        let (b1, b2) = (0.9f64, 0.999f64);
        let rate = lr * (1.0 - b2.powi(self.t)).sqrt() / (1.0 - b1.powi(self.t));
        for (i, g) in grads.into_iter().enumerate() {
            for (key, g) in g {
                let m = self.m[i].get_mut(key).unwrap();
                let v = self.v[i].get_mut(key).unwrap();
                let p = &mut self.params[i].get_mut(key).unwrap().v;
                for j in 0..g.len() {
                    let gj = g[j] * scale;
                    m[j] = b1 * m[j] + (1.0 - b1) * gj;
                    v[j] = b2 * v[j] + (1.0 - b2) * gj * gj;
                    p[j] -= rate * m[j] / (v[j].sqrt() + 1e-8);
                }
            }
        }
    }

    fn trained(&self, params: &[Params], inputs: usize) -> R<Value> {
        nn_bridge::with_params(&self.model, params, inputs)
    }
}

fn argmax(v: &[f64]) -> usize {
    v.iter().enumerate().fold((0, f64::NEG_INFINITY), |best, (i, &x)| if x > best.1 { (i, x) } else { best }).0
}

fn softmax(v: &[f64]) -> Vec<f64> {
    let top = v.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    let ex: Vec<f64> = v.iter().map(|x| (x - top).exp()).collect();
    let sum: f64 = ex.iter().sum();
    ex.iter().map(|x| x / sum).collect()
}

// ----------------------------------------------------------------- options

struct Options<'a> {
    style: &'a [(String, Value)],
    who: &'a str,
}

impl Options<'_> {
    fn get(&self, key: &str) -> Option<Value> {
        style_entry(self.style, key).map(|(_, v)| v.clone())
    }

    fn number(&self, key: &str, default: f64, low: f64, high: f64) -> R<f64> {
        let Some(v) = self.get(key) else { return Ok(default) };
        let x = v.as_num().map_err(|msg| EvalError { msg })?;
        if !(x >= low && x <= high) {
            return e(format!("{}: {key} must be between {low} and {high}, got {x}", self.who));
        }
        Ok(x)
    }

    fn count(&self, key: &str, default: usize) -> R<usize> {
        let x = self.number(key, default as f64, 1.0, 1e9)?;
        if x.fract() != 0.0 {
            return e(format!("{}: {key} must be a whole number, got {x}", self.who));
        }
        Ok(x as usize)
    }

    fn flag(&self, key: &str, default: bool) -> R<bool> {
        match self.get(key) {
            Some(Value::Bool(b)) => Ok(b),
            Some(_) => e(format!("{}: {key} must be true or false", self.who)),
            None => Ok(default),
        }
    }
}

fn episodes_arg(args: &[Value], style: &[(String, Value)], default: usize, who: &str) -> R<usize> {
    let given = match arg_get(args, 1) {
        Some(v) => Some(v.as_num().map_err(|msg| EvalError { msg })?),
        None => style_num(style, "episodes"),
    };
    match given {
        Some(x) if x >= 1.0 && x.fract() == 0.0 => Ok(x as usize),
        Some(x) => e(format!("{who}: episodes must be a positive whole number, got {x}")),
        None => Ok(default),
    }
}

// ---------------------------------------------------------------- progress

/// Episode rewards, the best weights so far, early stopping and reporting.
struct Progress {
    rewards: Vec<f64>,
    lengths: Vec<f64>,
    best: Option<(f64, Vec<Params>)>,
    keep_best: bool,
    stop_at: f64,
    verbose: bool,
    episodes: usize,
}

const WINDOW: usize = 20;

impl Progress {
    fn new(o: &Options, episodes: usize) -> R<Progress> {
        Ok(Progress {
            rewards: Vec::new(),
            lengths: Vec::new(),
            best: None,
            keep_best: o.flag("keep_best", true)?,
            stop_at: o.number("stop_at", f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY)?,
            verbose: o.flag("verbose", false)?,
            episodes,
        })
    }

    fn recent(&self) -> f64 {
        let tail = &self.rewards[self.rewards.len().saturating_sub(WINDOW)..];
        tail.iter().sum::<f64>() / tail.len().max(1) as f64
    }

    /// Records one episode; true when `stop_at` has been reached.
    fn episode(&mut self, interp: &mut Interp, reward: f64, length: usize, params: &[Params]) -> bool {
        self.rewards.push(reward);
        self.lengths.push(length as f64);
        let full = self.rewards.len() >= WINDOW;
        let mean = self.recent();
        if self.keep_best && full && self.best.as_ref().is_none_or(|(b, _)| mean >= *b) {
            self.best = Some((mean, params.to_vec()));
        }
        if self.verbose && (self.rewards.len() % WINDOW == 0 || self.rewards.len() == self.episodes) {
            let line = format!("episode {}/{}  mean reward of last {} {:.2}\n", self.rewards.len(), self.episodes, WINDOW.min(self.rewards.len()), mean);
            interp.out.push_str(&line);
            if let Some(cb) = interp.on_print.as_mut() {
                cb(&line);
            }
        }
        full && mean >= self.stop_at
    }

    fn agent(self, kind: &str, net: &Net, inputs: usize, env: &Env, seen: &Observer, extra: Vec<(String, Value)>) -> R<Value> {
        let params = self.best.as_ref().map(|b| &b.1).unwrap_or(&net.params);
        let mut fields = vec![
            ("net".to_string(), net.trained(params, inputs)?),
            ("rewards".to_string(), vector(self.rewards)),
            ("lengths".to_string(), vector(self.lengths)),
            ("n_actions".to_string(), num(env.actions as f64)),
        ];
        if let Some(n) = seen.states {
            fields.push(("n_states".to_string(), num(n as f64)));
        }
        if let Some(f) = &seen.function {
            fields.push(("observe".to_string(), f.clone()));
        }
        fields.extend(extra);
        Ok(Value::Model(Arc::new(ModelHandle::new(kind, fields))))
    }
}

// --------------------------------------------------------------------- DQN

struct Memory {
    obs: Vec<f64>,
    next: Vec<f64>,
    action: Vec<usize>,
    reward: Vec<f64>,
    terminal: Vec<bool>,
    width: usize,
    capacity: usize,
    at: usize,
}

impl Memory {
    fn push(&mut self, obs: &[f64], action: usize, reward: f64, next: &[f64], terminal: bool) {
        if self.action.len() < self.capacity {
            self.obs.extend_from_slice(obs);
            self.next.extend_from_slice(next);
            self.action.push(action);
            self.reward.push(reward);
            self.terminal.push(terminal);
        } else {
            let (i, w) = (self.at, self.width);
            self.obs[i * w..(i + 1) * w].copy_from_slice(obs);
            self.next[i * w..(i + 1) * w].copy_from_slice(next);
            self.action[i] = action;
            self.reward[i] = reward;
            self.terminal[i] = terminal;
        }
        self.at = (self.at + 1) % self.capacity;
    }
}

fn sized(seen: Vec<f64>, width: usize) -> R<Vec<f64>> {
    if seen.len() != width {
        return e(format!("rl_env: states changed size from {width} to {} values", seen.len()));
    }
    Ok(seen)
}

fn dqn(interp: &mut Interp, env: Env, args: &[Value], style: &[(String, Value)]) -> R<Value> {
    let o = Options { style, who: "dqn" };
    let episodes = episodes_arg(args, style, 300, "dqn")?;
    let gamma = o.number("gamma", 0.99, 0.0, 1.0)?;
    let lr = o.number("lr", 1e-3, 0.0, 10.0)?;
    let eps_start = o.number("epsilon", 1.0, 0.0, 1.0)?;
    let eps_end = o.number("epsilon_end", 0.05, 0.0, 1.0)?;
    let explore = o.number("explore", 0.5, 0.0, 1.0)?;
    let batch = o.count("batch_size", 64)?;
    let capacity = o.count("buffer", 20_000)?.max(batch);
    let warmup = o.count("warmup", 500)?.max(batch);
    let every = o.count("train_every", 1)?;
    let sync = o.count("target_every", 250)?;
    let max_steps = o.count("max_steps", 500)?;
    let hidden = o.count("hidden", 64)?;
    let double = o.flag("double", true)?;
    let mut progress = Progress::new(&o, episodes)?;
    let seen = Observer::of_env(&env);

    let mut state = env.reset(interp)?;
    let mut obs = seen.see(interp, &state)?;
    let width = obs.len();
    let mut net = Net::new(interp, o.get("net"), width, env.actions, hidden, "relu", "dqn")?;
    net.choose(&o.get("optimizer"), "dqn")?;
    let mut target = net.params.clone();
    let mut memory = Memory { obs: Vec::new(), next: Vec::new(), action: Vec::new(), reward: Vec::new(), terminal: Vec::new(), width, capacity, at: 0 };
    let (mut steps, k) = (0usize, env.actions);

    for episode in 0..episodes {
        if episode > 0 {
            state = env.reset(interp)?;
            obs = sized(seen.see(interp, &state)?, width)?;
        }
        let span = (explore * episodes as f64).max(1.0);
        let epsilon = eps_start + (eps_end - eps_start) * (episode as f64 / span).min(1.0);
        let (mut total, mut length) = (0.0, 0);
        while length < max_steps {
            let action = if interp.rng.uniform() < epsilon {
                ((interp.rng.uniform() * k as f64) as usize).min(k - 1)
            } else {
                argmax(&net.run(&obs, 1).out)
            };
            let (next_state, reward, done) = env.step(interp, &state, action)?;
            let next_obs = sized(seen.see(interp, &next_state)?, width)?;
            // Running out of steps is not terminal: the value carries on.
            memory.push(&obs, action, reward, &next_obs, done);
            state = next_state;
            obs = next_obs;
            total += reward;
            length += 1;
            steps += 1;
            if memory.action.len() >= warmup && steps % every == 0 {
                let size = memory.action.len();
                let picks: Vec<usize> = (0..batch).map(|_| ((interp.rng.uniform() * size as f64) as usize).min(size - 1)).collect();
                let gather = |from: &[f64]| picks.iter().flat_map(|&i| from[i * width..(i + 1) * width].iter().cloned()).collect::<Vec<_>>();
                let (x, x2) = (gather(&memory.obs), gather(&memory.next));
                let later = nn::forward(&net.layers, &target, &x2, batch, false, &mut || 1.0).out;
                let chooser = if double { net.run(&x2, batch).out } else { later.clone() };
                let pass = net.run(&x, batch);
                let mut dout = vec![0.0; batch * k];
                for (row, &i) in picks.iter().enumerate() {
                    let ahead = if memory.terminal[i] { 0.0 } else { gamma * later[row * k + argmax(&chooser[row * k..(row + 1) * k])] };
                    let at = row * k + memory.action[i];
                    // Huber loss: the error, clipped to [-1, 1].
                    dout[at] = (pass.out[at] - memory.reward[i] - ahead).clamp(-1.0, 1.0) / batch as f64;
                }
                net.learn(&pass, &dout, batch, lr, 10.0);
            }
            if steps % sync == 0 {
                target = net.params.clone();
            }
            if done {
                break;
            }
        }
        if progress.episode(interp, total, length, &net.params) {
            break;
        }
    }
    progress.agent("dqn", &net, width, &env, &seen, Vec::new())
}

// -------------------------------------------------------- policy gradients

#[derive(Default)]
struct Rollout {
    obs: Vec<f64>,
    action: Vec<usize>,
    logp: Vec<f64>,
    advantage: Vec<f64>,
    returns: Vec<f64>,
}

/// `ppo` and `reinforce` (the same loop without clipping or repeated passes).
fn policy_gradient(interp: &mut Interp, env: Env, args: &[Value], style: &[(String, Value)], who: &str) -> R<Value> {
    let ppo = who == "ppo";
    let o = Options { style, who };
    let episodes = episodes_arg(args, style, 500, who)?;
    let gamma = o.number("gamma", 0.99, 0.0, 1.0)?;
    let lambda = o.number("lambda", if ppo { 0.95 } else { 1.0 }, 0.0, 1.0)?;
    let lr = o.number("lr", if ppo { 3e-3 } else { 1e-2 }, 0.0, 10.0)?;
    let entropy = o.number("entropy", 0.01, 0.0, 10.0)?;
    let clip = if ppo { o.number("clip", 0.2, 0.0, 10.0)? } else { f64::INFINITY };
    let passes = if ppo { o.count("passes", 8)? } else { 1 };
    let horizon = o.count("horizon", if ppo { 1024 } else { 512 })?;
    let batch = if ppo { o.count("batch_size", 64)? } else { usize::MAX };
    let max_steps = o.count("max_steps", 500)?;
    let hidden = o.count("hidden", 64)?;
    let mut progress = Progress::new(&o, episodes)?;
    let seen = Observer::of_env(&env);

    let first = env.reset(interp)?;
    let width = seen.see(interp, &first)?.len();
    let mut policy = Net::new(interp, o.get("net"), width, env.actions, hidden, "tanh", who)?;
    let mut critic = Net::new(interp, o.get("value_net"), width, 1, hidden, "tanh", who)?;
    policy.choose(&o.get("optimizer"), who)?;
    critic.choose(&o.get("optimizer"), who)?;
    let k = env.actions;
    let mut pending = Some(first);
    let mut played = 0;
    let mut stop = false;

    while played < episodes && !stop {
        let mut roll = Rollout::default();
        while roll.action.len() < horizon && played < episodes && !stop {
            let mut state = match pending.take() {
                Some(s) => s,
                None => env.reset(interp)?,
            };
            let mut obs = sized(seen.see(interp, &state)?, width)?;
            let (mut rewards, mut values) = (Vec::new(), Vec::new());
            let (mut total, mut terminal) = (0.0, false);
            while rewards.len() < max_steps && !terminal {
                let p = softmax(&policy.run(&obs, 1).out);
                let mut left = interp.rng.uniform();
                let mut action = k - 1;
                for (i, pi) in p.iter().enumerate() {
                    left -= pi;
                    if left <= 0.0 {
                        action = i;
                        break;
                    }
                }
                let (next_state, reward, done) = env.step(interp, &state, action)?;
                values.push(critic.run(&obs, 1).out[0]);
                roll.obs.extend_from_slice(&obs);
                roll.action.push(action);
                roll.logp.push(p[action].max(1e-300).ln());
                rewards.push(reward);
                total += reward;
                state = next_state;
                obs = sized(seen.see(interp, &state)?, width)?;
                terminal = done;
            }
            // Generalised advantage estimation, bootstrapping a cut-off episode.
            let mut next_value = if terminal { 0.0 } else { critic.run(&obs, 1).out[0] };
            let mut running = 0.0;
            let mut adv = vec![0.0; rewards.len()];
            for t in (0..rewards.len()).rev() {
                let surprise = rewards[t] + gamma * next_value - values[t];
                running = surprise + gamma * lambda * running;
                adv[t] = running;
                next_value = values[t];
            }
            roll.returns.extend(adv.iter().zip(&values).map(|(a, v)| a + v));
            roll.advantage.extend(adv);
            played += 1;
            stop = progress.episode(interp, total, rewards.len(), &policy.params);
        }
        let n = roll.action.len();
        let mean = roll.advantage.iter().sum::<f64>() / n as f64;
        let std = (roll.advantage.iter().map(|a| (a - mean).powi(2)).sum::<f64>() / n as f64).sqrt();
        roll.advantage.iter_mut().for_each(|a| *a = (*a - mean) / (std + 1e-8));
        let size = batch.min(n);
        let critic_passes = if ppo { 1 } else { 10 };
        for _ in 0..passes {
            let mut order: Vec<usize> = (0..n).collect();
            for i in (1..n).rev() {
                order.swap(i, ((interp.rng.uniform() * (i + 1) as f64) as usize).min(i));
            }
            for picks in order.chunks(size) {
                let m = picks.len();
                let x: Vec<f64> = picks.iter().flat_map(|&i| roll.obs[i * width..(i + 1) * width].iter().cloned()).collect();
                let pass = policy.run(&x, m);
                let mut dout = vec![0.0; m * k];
                for (row, &i) in picks.iter().enumerate() {
                    let p = softmax(&pass.out[row * k..(row + 1) * k]);
                    let a = roll.action[i];
                    let ratio = if ppo { (p[a].max(1e-300).ln() - roll.logp[i]).exp() } else { 1.0 };
                    let adv = roll.advantage[i];
                    // PPO ignores a sample whose ratio already moved past the clip.
                    let held = (adv > 0.0 && ratio > 1.0 + clip) || (adv < 0.0 && ratio < 1.0 - clip);
                    let h: f64 = -p.iter().map(|v| v * v.max(1e-300).ln()).sum::<f64>();
                    for j in 0..k {
                        let pull = if held { 0.0 } else { -adv * ratio * ((j == a) as u8 as f64 - p[j]) };
                        let spread = entropy * p[j] * (p[j].max(1e-300).ln() + h);
                        dout[row * k + j] = (pull + spread) / m as f64;
                    }
                }
                policy.learn(&pass, &dout, m, lr, 0.5);
                for _ in 0..critic_passes {
                    let value = critic.run(&x, m);
                    let dv: Vec<f64> = picks.iter().enumerate().map(|(row, &i)| (value.out[row] - roll.returns[i]) / m as f64).collect();
                    critic.learn(&value, &dv, m, lr, 10.0);
                }
            }
        }
    }
    let value = critic.trained(&critic.params, width)?;
    progress.agent(who, &policy, width, &env, &seen, vec![("value_net".to_string(), value)])
}

// -------------------------------------------------------- using the result

/// The greedy action of a trained agent for `state`.
pub(crate) fn predict(interp: &mut Interp, agent: &ModelHandle, state: &Value) -> R<Value> {
    let Some(Value::Model(net)) = agent.field("net") else { return e(format!("predict: malformed `{}` agent (no net)", agent.kind)) };
    let obs = Observer::of_agent(agent).see(interp, state)?;
    let (layers, params) = nn_bridge::native(net, obs.len())?;
    let out = nn::forward(&layers, &params, &obs, 1, false, &mut || 1.0).out;
    Ok(num(argmax(&out) as f64))
}

/// `rl_evaluate(env, policy, [episodes=10])`: no exploration, no learning.
fn evaluate(interp: &mut Interp, env: Env, args: &[Value], style: &[(String, Value)]) -> R<Value> {
    let o = Options { style, who: "rl_evaluate" };
    let Some(policy) = arg_get(args, 1).cloned() else { return e("rl_evaluate(env, policy): needs a trained agent or a function of the state") };
    let episodes = match arg_get(args, 2) {
        Some(v) => v.as_index().map_err(|msg| EvalError { msg })?,
        None => o.count("episodes", 10)?,
    };
    if episodes == 0 {
        return e("rl_evaluate: episodes must be at least 1");
    }
    let max_steps = o.count("max_steps", 500)?;
    let (mut rewards, mut lengths) = (Vec::new(), Vec::new());
    for _ in 0..episodes {
        let mut state = env.reset(interp)?;
        let (mut total, mut length, mut done) = (0.0, 0, false);
        while length < max_steps && !done {
            let action = match &policy {
                Value::Model(m) if is_agent(&m.kind) => predict(interp, m, &state)?,
                Value::Model(m) if m.kind == "q_learning" || m.kind == "sarsa" => {
                    let s = state.as_index().map_err(|msg| EvalError { msg })?;
                    match m.field("q_table") {
                        Some(Value::Mat(q)) if s < q.rows() => num(greedy_action(q, s) as f64),
                        _ => return e(format!("rl_evaluate: state {s} is not in the q_table")),
                    }
                }
                f => interp.call_fn_args(f, vec![state.clone()])?,
            };
            let action = action.as_index().map_err(|msg| EvalError { msg })?;
            if action >= env.actions {
                return e(format!("rl_evaluate: action {action} is out of range (0..{})", env.actions - 1));
            }
            let (next, reward, d) = env.step(interp, &state, action)?;
            state = next;
            total += reward;
            length += 1;
            done = d;
        }
        rewards.push(total);
        lengths.push(length as f64);
    }
    let mean = rewards.iter().sum::<f64>() / episodes as f64;
    Ok(Value::Record(Arc::new(vec![
        ("mean".to_string(), num(mean)),
        ("rewards".to_string(), vector(rewards)),
        ("lengths".to_string(), vector(lengths)),
    ])))
}

/// `rl_env(reset, step, actions=, [states=], [observe=])`.
fn environment(args: &[Value], style: &[(String, Value)]) -> R<Value> {
    let o = Options { style, who: "rl_env" };
    let callable = |v: Option<Value>, what: &str| match v {
        Some(v @ (Value::Func(_) | Value::Str(_))) => Ok(v),
        _ => e(format!("rl_env(reset, step, actions=): `{what}` must be a function")),
    };
    let reset = callable(arg_get(args, 0).cloned().or_else(|| o.get("reset")), "reset")?;
    let step = callable(arg_get(args, 1).cloned().or_else(|| o.get("step")), "step")?;
    if o.get("actions").is_none() {
        return e("rl_env: say how many actions there are with actions=");
    }
    let mut fields = vec![("reset".to_string(), reset), ("step".to_string(), step), ("n_actions".to_string(), num(o.count("actions", 2)? as f64))];
    if o.get("states").is_some() {
        fields.push(("n_states".to_string(), num(o.count("states", 1)? as f64)));
    }
    if let Some(f) = o.get("observe") {
        fields.push(("observe".to_string(), callable(Some(f), "observe")?));
    }
    Ok(Value::Model(Arc::new(ModelHandle::new("rl_env", fields))))
}

pub(crate) fn builtin(interp: &mut Interp, name: &str, args: &[Value], style: &[(String, Value)], seed: Option<u64>) -> R<Value> {
    if name == "rl_env" {
        return environment(args, style);
    }
    let env = match arg_get(args, 0) {
        Some(v) => Env::new(v, name)?,
        None => return e(format!("{name}: needs an environment")),
    };
    if let Some(s) = seed {
        interp.rng = Rng::new(s);
    }
    match name {
        "dqn" => dqn(interp, env, args, style),
        "rl_evaluate" => evaluate(interp, env, args, style),
        _ => policy_gradient(interp, env, args, style, name),
    }
}
