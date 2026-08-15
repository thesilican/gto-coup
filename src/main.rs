use gto_coup::*;
use std::collections::{HashMap, VecDeque};

/// Outcome of the match, always from the first player's (player 0's) point of view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    Win,
    Draw,
    Loss,
}

/// Solve a fully-observable, deterministic Coup position for player 0.
///
/// The game graph is finite (coins are capped by the forced-coup-at-10 rule, and
/// influence only ever decreases), so we solve it exactly with retrograde analysis
/// rather than a depth-limited search:
///
///   1. Forward pass: enumerate every state reachable from `start`, recording each
///      state's successors, whose turn it is, and the winner if it is terminal.
///   2. Backward pass: propagate Win/Loss labels from terminal states.
///        - A node where player 0 moves is a Win if ANY successor is a Win;
///          it is a Loss only if EVERY successor is a Loss.
///        - A node where player 1 moves is a Loss if ANY successor is a Loss;
///          it is a Win only if EVERY successor is a Win.
///
/// Any node that is never proven a Win or a Loss is a Draw. Because a state is
/// identified by the *entire* game position, this is exactly the "infinite play
/// (including any repeating loop of forced actions) counts as a draw" rule: a
/// player who can neither force a win nor be forced to lose will simply keep
/// playing forever, which we score as a draw.
fn solve(start: Game) -> Outcome {
    // ---- 1. Forward pass: enumerate the reachable state graph. ----
    let mut index: HashMap<Game, usize> = HashMap::new();
    let mut states: Vec<Game> = Vec::new();
    let mut succ: Vec<Vec<usize>> = Vec::new();
    let mut mover: Vec<usize> = Vec::new(); // player to move (unused for terminal nodes)
    let mut winner: Vec<Option<usize>> = Vec::new(); // Some(p) iff terminal

    let mut frontier: VecDeque<usize> = VecDeque::new();

    // Intern a state, returning its node index and whether it was newly created.
    let intern = |g: Game,
                  index: &mut HashMap<Game, usize>,
                  states: &mut Vec<Game>,
                  succ: &mut Vec<Vec<usize>>,
                  mover: &mut Vec<usize>,
                  winner: &mut Vec<Option<usize>>|
     -> (usize, bool) {
        match index.get(&g) {
            Some(&i) => (i, false),
            None => {
                let i = states.len();
                index.insert(g, i);
                states.push(g);
                succ.push(Vec::new());
                mover.push(0);
                winner.push(None);
                (i, true)
            }
        }
    };

    let (start_idx, _) = intern(
        start,
        &mut index,
        &mut states,
        &mut succ,
        &mut mover,
        &mut winner,
    );
    frontier.push_back(start_idx);

    while let Some(u) = frontier.pop_front() {
        let g = states[u];

        // Terminal: exactly one player left standing. No successors.
        if let Some(w) = g.winner() {
            winner[u] = Some(w);
            continue;
        }

        mover[u] = g.active();
        let mut children = Vec::new();
        for action in g.generate_actions() {
            let mut next = g;
            next.apply_action(action);
            let (ci, is_new) = intern(
                next,
                &mut index,
                &mut states,
                &mut succ,
                &mut mover,
                &mut winner,
            );
            if is_new {
                frontier.push_back(ci);
            }
            children.push(ci);
        }
        succ[u] = children;
    }

    let n = states.len();

    // ---- 2. Backward pass: retrograde analysis. ----
    // Build reverse edges and remaining out-degrees.
    let mut preds: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut remaining: Vec<usize> = vec![0; n];
    for u in 0..n {
        remaining[u] = succ[u].len();
        for &v in &succ[u] {
            preds[v].push(u);
        }
    }

    // Seed the queue with terminal states.
    let mut label: Vec<Option<Outcome>> = vec![None; n];
    let mut queue: VecDeque<usize> = VecDeque::new();
    for u in 0..n {
        if let Some(w) = winner[u] {
            label[u] = Some(if w == 0 { Outcome::Win } else { Outcome::Loss });
            queue.push_back(u);
        }
    }

    // Propagate. A successor value `v` resolves predecessor `u` when it is the
    // mover's most-preferred outcome (Win for player 0, Loss for player 1);
    // otherwise it just rules out one option, and once every option is ruled out
    // the mover is stuck with their worst case. Draw-valued nodes are never
    // enqueued, so a reachable draw keeps `remaining[u] > 0` forever — which is
    // precisely why loop states resolve to Draw.
    while let Some(v) = queue.pop_front() {
        let vval = label[v].unwrap();
        for &u in preds[v].clone().iter() {
            if label[u].is_some() {
                continue;
            }
            let mover_gets_top = match mover[u] {
                0 => vval == Outcome::Win,
                _ => vval == Outcome::Loss,
            };
            if mover_gets_top {
                label[u] = Some(vval);
                queue.push_back(u);
            } else {
                remaining[u] -= 1;
                if remaining[u] == 0 {
                    // Every successor resolved and none was the mover's best, and
                    // none was a Draw (draws never reach here) → forced worst case.
                    label[u] = Some(if mover[u] == 0 {
                        Outcome::Loss
                    } else {
                        Outcome::Win
                    });
                    queue.push_back(u);
                }
            }
        }
    }

    label[start_idx].unwrap_or(Outcome::Draw)
}

/// The five roles, in enum order.
const ROLES: [Role; 5] = [
    Role::Ambassador,
    Role::Assassin,
    Role::Captain,
    Role::Contessa,
    Role::Duke,
];

fn role_short(r: Role) -> &'static str {
    match r {
        Role::Ambassador => "Amb",
        Role::Assassin => "Asn",
        Role::Captain => "Cap",
        Role::Contessa => "Con",
        Role::Duke => "Duk",
    }
}

/// All 15 distinct two-role starting hands (unordered pairs with repetition).
fn all_hands() -> Vec<(String, PlayerRoles)> {
    let mut out = Vec::new();
    for i in 0..ROLES.len() {
        for j in i..ROLES.len() {
            let label = format!("{}+{}", role_short(ROLES[i]), role_short(ROLES[j]));
            out.push((label, PlayerRoles::new_two(ROLES[i], ROLES[j])));
        }
    }
    out
}

/// All 35 distinct three-role pools (unordered multisets with repetition).
fn all_pools() -> Vec<[Role; 3]> {
    let mut out = Vec::new();
    for i in 0..ROLES.len() {
        for j in i..ROLES.len() {
            for k in j..ROLES.len() {
                out.push([ROLES[i], ROLES[j], ROLES[k]]);
            }
        }
    }
    out
}

fn main() {
    let hands = all_hands();
    let pools = all_pools();
    let n = hands.len();

    // matrix[i][j] = (wins, draws, losses) for player 0, aggregated over every
    // pool, when player 0 holds hands[i] and player 1 holds hands[j].
    let mut matrix = vec![vec![(0u32, 0u32, 0u32); n]; n];

    for i in 0..n {
        for j in 0..n {
            for pool in &pools {
                let game = Game::new(hands[i].1, hands[j].1, 0, *pool);
                match solve(game) {
                    Outcome::Win => matrix[i][j].0 += 1,
                    Outcome::Draw => matrix[i][j].1 += 1,
                    Outcome::Loss => matrix[i][j].2 += 1,
                }
            }
        }
        eprintln!("solving... row {}/{}", i + 1, n);
    }

    let np = pools.len() as f64;
    // First player's score in matchup (i, j): (wins + draws/2) / pools, as a percent.
    let score = |i: usize, j: usize| -> f64 {
        let (w, d, _l) = matrix[i][j];
        100.0 * (w as f64 + d as f64 / 2.0) / np
    };

    println!(
        "FACE-UP COUP  —  SOLVED MATCHUP TABLE\n\
         {} games : {} first-player hands x {} second-player hands x {} court pools\n\
         Each cell = FIRST player's win% (wins + ½·draws) over all {} pools.\n",
        n * n * pools.len(),
        n,
        n,
        pools.len(),
        pools.len(),
    );

    // Hand index legend.
    println!("HANDS");
    for (idx, (label, _)) in hands.iter().enumerate() {
        print!("  {:>2} {:<8}", idx + 1, label);
        if (idx + 1) % 3 == 0 {
            println!();
        }
    }
    if n % 3 != 0 {
        println!();
    }
    println!();

    // Matchup grid: rows = first player, cols = second player, cell = first player's win%.
    println!("MATCHUP GRID  (row = first player, col = second player, value = first player win%)");
    print!("            "); // 12-wide row-label gutter
    for j in 0..n {
        print!(" {:>3}", j + 1);
    }
    println!();
    print!("            ");
    for _ in 0..n {
        print!(" ---");
    }
    println!();
    for i in 0..n {
        print!("{:>2} {:<8} |", i + 1, hands[i].0);
        for j in 0..n {
            print!(" {:>3}", score(i, j).round() as i64);
        }
        println!();
    }
    println!();

    // Opening tier list, per seat.
    let mut first_rank: Vec<(f64, &str)> = (0..n)
        .map(|i| {
            let avg = (0..n).map(|j| score(i, j)).sum::<f64>() / n as f64;
            (avg, hands[i].0.as_str())
        })
        .collect();
    let mut second_rank: Vec<(f64, &str)> = (0..n)
        .map(|j| {
            let avg = (0..n).map(|i| 100.0 - score(i, j)).sum::<f64>() / n as f64;
            (avg, hands[j].0.as_str())
        })
        .collect();
    first_rank.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
    second_rank.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());

    let bar = |pct: f64| -> String { "█".repeat((pct / 5.0).round() as usize) };

    println!("OPENING TIER LIST  (average win% vs. the whole field)");
    println!("  {:<26}   {}", "GOING FIRST", "GOING SECOND");
    for r in 0..n {
        let (fv, fh) = first_rank[r];
        let (sv, sh) = second_rank[r];
        println!(
            "  {:<8} {:>5.1}%  {:<20}   {:<8} {:>5.1}%  {}",
            fh,
            fv,
            bar(fv),
            sh,
            sv,
            bar(sv),
        );
    }
}
