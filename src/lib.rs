use std::{cmp::min, collections::HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Role {
    Ambassador,
    Assassin,
    Captain,
    Contessa,
    Duke,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RoleSet {
    // If a player has two roles, they must be in sorted order
    Two([Role; 2]),
    One(Role),
    Zero,
}

impl RoleSet {
    pub fn new_zero() -> Self {
        RoleSet::Zero
    }

    pub fn new_one(role: Role) -> Self {
        RoleSet::One(role)
    }

    pub fn new_two(role1: Role, role2: Role) -> Self {
        let mut roles = [role1, role2];
        roles.sort();
        RoleSet::Two(roles)
    }

    fn has(&self, role: Role) -> bool {
        match self {
            &RoleSet::Two([r1, r2]) => r1 == role || r2 == role,
            &RoleSet::One(r) => r == role,
            &RoleSet::Zero => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Player {
    coins: u8,
    roles: RoleSet,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Action {
    // Main Actions
    Income,
    ForeignAid,
    Coup(u8),
    Tax,
    Assassinate(u8),
    Exchange(RoleSet),
    Steal(u8),
    // Response: allow action
    Allow,
    // Response: block action
    Block,
    // Response: flip role
    Flip(u8),
}

// How many players are in the game
pub const PLAYER_COUNT: usize = 2;
// The number of roles in the exchange role pool
pub const ROLE_POOL_COUNT: usize = 3;

// Indicates whether the game is in a "response" state
// i.e. a player is making a choice in response to another player's action
// u8 is index of the player that is responding
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Response {
    None,
    ForeignAid(u8),
    Steal(u8),
    Assassinate(u8),
    Coup(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Game {
    // Index of active player. Invariant: this should never point to a dead player
    active: u8,
    response: Response,
    players: [Player; PLAYER_COUNT],
    pool: [Role; ROLE_POOL_COUNT],
}

impl Game {
    pub fn active(&self) -> usize {
        self.active as usize
    }

    pub fn winner(&self) -> Option<usize> {
        // Iterator over all players that are still alive
        let mut alive = (0..PLAYER_COUNT).filter(|&i| self.players[i].roles != RoleSet::Zero);
        match (alive.next(), alive.next()) {
            (Some(only), None) => Some(only),
            _ => None,
        }
    }

    pub fn new(p1: RoleSet, p2: RoleSet, coins: u8, pool: [Role; ROLE_POOL_COUNT]) -> Self {
        Game {
            active: 0,
            response: Response::None,
            players: [Player { coins, roles: p1 }, Player { coins, roles: p2 }],
            pool,
        }
    }

    pub fn generate_actions(&self) -> Vec<Action> {
        let mut buf = Vec::new();
        let active = self.active as usize;
        let active_player = &self.players[active];

        if active_player.roles == RoleSet::Zero {
            panic!("active player is dead");
        }

        // Handle if we're in a response state
        match self.response {
            Response::None => {}
            Response::ForeignAid(p_idx) => {
                let p = &self.players[p_idx as usize];
                assert!(p.roles.has(Role::Duke));
                buf.push(Action::Allow);
                buf.push(Action::Block);
                return buf;
            }
            Response::Steal(p_idx) => {
                let p = &self.players[p_idx as usize];
                assert!(p.roles.has(Role::Captain) || p.roles.has(Role::Ambassador));
                buf.push(Action::Allow);
                buf.push(Action::Block);
                return buf;
            }
            Response::Assassinate(p_idx) => {
                let p = &self.players[p_idx as usize];
                if p.roles.has(Role::Contessa) {
                    buf.push(Action::Block);
                }
                match p.roles {
                    RoleSet::Two(_) => {
                        buf.push(Action::Flip(0));
                        buf.push(Action::Flip(1));
                    }
                    RoleSet::One(_) => {
                        buf.push(Action::Flip(0));
                    }
                    RoleSet::Zero => {
                        panic!("player is dead");
                    }
                }
                return buf;
            }
            Response::Coup(p_idx) => {
                let p = &self.players[p_idx as usize];
                match p.roles {
                    RoleSet::Two(_) => {
                        buf.push(Action::Flip(0));
                        buf.push(Action::Flip(1));
                    }
                    RoleSet::One(_) => {
                        buf.push(Action::Flip(0));
                    }
                    RoleSet::Zero => {
                        panic!("player is dead");
                    }
                }
                return buf;
            }
        }

        // If the active player has 10 or more coins, they must coup
        if active_player.coins >= 10 {
            for i in 0..PLAYER_COUNT {
                if i == active {
                    continue;
                }
                buf.push(Action::Coup(i as u8));
            }
            return buf;
        }

        // Income is always allowed
        buf.push(Action::Income);

        // Foreign aid is always allowed
        buf.push(Action::ForeignAid);

        // Coup is allowed if the player has 7 or more coins
        if active_player.coins >= 7 {
            for i in 0..PLAYER_COUNT {
                if i == active {
                    continue;
                }
                buf.push(Action::Coup(i as u8));
            }
        }

        // Tax is allowed if the player has a Duke role
        if active_player.roles.has(Role::Duke) {
            buf.push(Action::Tax);
        }

        // Assassinate is allowed if the player has an Assassin role and 3 or more coins
        if active_player.roles.has(Role::Assassin) && active_player.coins >= 3 {
            for i in 0..PLAYER_COUNT {
                if i == active {
                    continue;
                }
                buf.push(Action::Assassinate(i as u8));
            }
        }

        // Exchange is allowed if the player has an Ambassador role
        if active_player.roles.has(Role::Ambassador) {
            let mut all = Vec::new();
            all.extend(&self.pool);
            match active_player.roles {
                RoleSet::Two(roles) => {
                    let mut set = HashSet::new();
                    all.extend(roles);
                    for i in 0..all.len() {
                        for j in 0..all.len() {
                            if i == j {
                                continue;
                            }
                            let role = RoleSet::new_two(all[i], all[j]);
                            if set.insert(role) {
                                buf.push(Action::Exchange(role));
                            }
                        }
                    }
                }
                RoleSet::One(r) => {
                    let mut set = HashSet::new();
                    all.push(r);
                    for i in 0..all.len() {
                        if set.insert(all[i]) {
                            buf.push(Action::Exchange(RoleSet::One(all[i])));
                        }
                    }
                }
                RoleSet::Zero => {}
            }
        }

        // Steal is allowed if the player has a Captain role
        if active_player.roles.has(Role::Captain) {
            for i in 0..PLAYER_COUNT {
                if i == active {
                    continue;
                }
                buf.push(Action::Steal(i as u8));
            }
        }
        buf.sort();
        buf
    }

    pub fn apply_action(&mut self, action: Action) {
        let active = self.active as usize;

        // Ensure that the active player is alive
        assert_ne!(self.players[active].roles, RoleSet::Zero);

        match (action, self.response) {
            (Action::Flip(role_idx), Response::Coup(p_idx) | Response::Assassinate(p_idx)) => {
                let player = &mut self.players[p_idx as usize];
                match (player.roles, role_idx) {
                    (RoleSet::Two(roles), 0) => {
                        player.roles = RoleSet::new_one(roles[1]);
                    }
                    (RoleSet::Two(roles), 1) => {
                        player.roles = RoleSet::new_one(roles[0]);
                    }
                    (RoleSet::One(_), 0) => {
                        player.roles = RoleSet::new_zero();
                    }
                    _ => panic!("invalid state"),
                }
                self.response = Response::None;
                self.advance_active();
            }
            (Action::Allow, Response::ForeignAid(p_idx)) => {
                let next_duke = ((p_idx as usize + 1)..PLAYER_COUNT)
                    .find(|&i| i != active && self.players[i].roles.has(Role::Duke));
                match next_duke {
                    Some(idx) => {
                        self.response = Response::ForeignAid(idx as u8);
                    }
                    None => {
                        self.response = Response::None;
                        self.players[active].coins += 2;
                        self.advance_active();
                    }
                }
            }
            (Action::Allow, Response::Steal(p_idx)) => {
                let player = &mut self.players[p_idx as usize];
                let stolen = min(2, player.coins);
                player.coins -= stolen;
                self.players[active].coins += stolen;
                self.response = Response::None;
                self.advance_active();
            }
            (
                Action::Block,
                Response::Assassinate(_) | Response::ForeignAid(_) | Response::Steal(_),
            ) => {
                self.response = Response::None;
                self.advance_active();
            }
            (Action::Income, Response::None) => {
                self.players[active].coins += 1;
                self.advance_active();
            }
            (Action::ForeignAid, Response::None) => {
                let next_duke = (0..PLAYER_COUNT)
                    .find(|&i| i != active && self.players[i].roles.has(Role::Duke));
                match next_duke {
                    Some(p_idx) => {
                        self.response = Response::ForeignAid(p_idx as u8);
                    }
                    None => {
                        self.players[active].coins += 2;
                        self.advance_active();
                    }
                }
            }
            (Action::Coup(p_idx), Response::None) => {
                assert!((p_idx as usize) < PLAYER_COUNT);
                assert!(self.players[active].coins >= 7);
                self.players[active].coins -= 7;
                self.response = Response::Coup(p_idx);
            }
            (Action::Tax, Response::None) => {
                assert!(self.players[active].roles.has(Role::Duke));
                self.players[active].coins += 3;
                self.advance_active();
            }
            (Action::Assassinate(p_idx), Response::None) => {
                assert!((p_idx as usize) < PLAYER_COUNT);
                assert!(self.players[active].roles.has(Role::Assassin));
                assert!(self.players[active].coins >= 3);
                self.players[active].coins -= 3;
                self.response = Response::Assassinate(p_idx);
            }
            (Action::Exchange(roles), Response::None) => {
                assert!(self.players[active].roles.has(Role::Ambassador));
                match (roles, self.players[active].roles) {
                    (RoleSet::Two(new), RoleSet::Two(old)) => {
                        let mut all = Vec::new();
                        all.extend(self.pool);
                        all.extend(old);
                        let idx1 = match all.iter().position(|&r| r == new[0]) {
                            Some(idx) => idx,
                            None => panic!("new role not in pool"),
                        };
                        let idx2 = match all
                            .iter()
                            .enumerate()
                            .position(|(i, &r)| i != idx1 && r == new[1])
                        {
                            Some(idx) => idx,
                            None => panic!("new role not in pool"),
                        };
                        let mut ptr = 0;
                        for (i, &role) in all.iter().enumerate() {
                            if i != idx1 && i != idx2 {
                                self.pool[ptr] = role;
                                ptr += 1;
                            }
                        }
                        assert_eq!(ptr, ROLE_POOL_COUNT);
                        self.pool.sort();
                        self.players[active].roles = RoleSet::new_two(all[idx1], all[idx2]);
                    }
                    (RoleSet::One(new), RoleSet::One(old)) => {
                        let mut all = Vec::new();
                        all.extend(self.pool);
                        all.push(old);
                        let idx = match all.iter().position(|&r| r == new) {
                            Some(idx) => idx,
                            None => panic!("new role not in pool"),
                        };
                        let mut ptr = 0;
                        for (i, &role) in all.iter().enumerate() {
                            if i != idx {
                                self.pool[ptr] = role;
                                ptr += 1;
                            }
                        }
                        assert_eq!(ptr, ROLE_POOL_COUNT);
                        self.pool.sort();
                        self.players[active].roles = RoleSet::new_one(all[idx]);
                    }
                    (RoleSet::Zero, RoleSet::Zero) => panic!("this shouldn't happen"),
                    _ => panic!("mismatched role count"),
                }
                self.players[active].roles = roles;
                self.advance_active();
            }
            (Action::Steal(p_idx), Response::None) => {
                assert!((p_idx as usize) < PLAYER_COUNT);
                assert!(self.players[active].roles.has(Role::Captain));
                if self.players[p_idx as usize].roles.has(Role::Ambassador)
                    || self.players[p_idx as usize].roles.has(Role::Captain)
                {
                    self.response = Response::Steal(p_idx);
                } else {
                    let stolen = min(2, self.players[p_idx as usize].coins);
                    self.players[p_idx as usize].coins -= stolen;
                    self.players[active].coins += stolen;
                    self.advance_active();
                }
            }
            _ => panic!("invalid action state"),
        }
    }

    fn advance_active(&mut self) {
        let mut new_active = (self.active as usize + 1) % PLAYER_COUNT;
        while self.players[new_active].roles == RoleSet::Zero {
            new_active = (new_active + 1) % PLAYER_COUNT;
        }
        self.active = new_active as u8;
    }
}
