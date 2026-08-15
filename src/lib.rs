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
pub enum PlayerRoles {
    Two(Role, Role),
    One(Role),
    Zero,
}

impl PlayerRoles {
    pub fn new_zero() -> Self {
        PlayerRoles::Zero
    }

    pub fn new_one(role: Role) -> Self {
        PlayerRoles::One(role)
    }

    pub fn new_two(role1: Role, role2: Role) -> Self {
        let (r1, r2) = if role1 < role2 {
            (role1, role2)
        } else {
            (role2, role1)
        };
        PlayerRoles::Two(r1, r2)
    }

    fn has(&self, role: Role) -> bool {
        match self {
            &PlayerRoles::Two(r1, r2) => r1 == role || r2 == role,
            &PlayerRoles::One(r) => r == role,
            &PlayerRoles::Zero => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Player {
    coins: u8,
    roles: PlayerRoles,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Action {
    Income,
    ForeignAid,
    Coup(u8),
    Tax,
    Assassinate(u8),
    Exchange(PlayerRoles),
    Steal(u8),
    FlipRole(u8),
}

pub const PLAYER_COUNT: usize = 2;
pub const ROLE_POOL_COUNT: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Game {
    active: u8,
    couped: Option<u8>,
    players: [Player; PLAYER_COUNT],
    role_pool: [Role; ROLE_POOL_COUNT],
}

impl Game {
    /// Index of the player whose turn it is.
    pub fn active(&self) -> usize {
        self.active as usize
    }

    /// If the game is over (exactly one player still has any influence),
    /// returns the index of the sole surviving player. Otherwise `None`.
    pub fn winner(&self) -> Option<usize> {
        let mut alive = (0..PLAYER_COUNT).filter(|&i| self.players[i].roles != PlayerRoles::Zero);
        match (alive.next(), alive.next()) {
            (Some(only), None) => Some(only),
            _ => None,
        }
    }

    pub fn new(
        p1_roles: PlayerRoles,
        p2_roles: PlayerRoles,
        starting_coins: u8,
        role_pool: [Role; ROLE_POOL_COUNT],
    ) -> Self {
        Game {
            active: 0,
            couped: None,
            players: [
                Player {
                    coins: starting_coins,
                    roles: p1_roles,
                },
                Player {
                    coins: starting_coins,
                    roles: p2_roles,
                },
            ],
            role_pool,
        }
    }

    pub fn generate_actions(&self) -> Vec<Action> {
        let mut buf = Vec::new();
        let active = self.active as usize;
        let active_player = &self.players[active];

        if active_player.roles == PlayerRoles::Zero {
            panic!("active player is dead");
        }

        // If we're in a couped state, the only legal action is FlipRole
        match self.couped {
            Some(p_idx) => {
                if p_idx as usize >= PLAYER_COUNT {
                    panic!("player index out of bounds");
                }
                let p = &self.players[p_idx as usize];
                match p.roles {
                    PlayerRoles::Two(_, _) => {
                        buf.push(Action::FlipRole(0));
                        buf.push(Action::FlipRole(1));
                    }
                    PlayerRoles::One(_) => {
                        buf.push(Action::FlipRole(0));
                    }
                    PlayerRoles::Zero => {
                        panic!("player is already dead");
                    }
                }
                return buf;
            }
            None => {}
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
            all.extend_from_slice(&self.role_pool);
            match active_player.roles {
                PlayerRoles::Two(r1, r2) => {
                    let mut set = HashSet::new();
                    all.push(r1);
                    all.push(r2);
                    for i in 0..all.len() {
                        for j in 0..all.len() {
                            if i == j {
                                continue;
                            }
                            let role = PlayerRoles::new_two(all[i], all[j]);
                            if set.insert(role) {
                                buf.push(Action::Exchange(role));
                            }
                        }
                    }
                }
                PlayerRoles::One(r) => {
                    let mut set = HashSet::new();
                    all.push(r);
                    for i in 0..all.len() {
                        if set.insert(all[i]) {
                            buf.push(Action::Exchange(PlayerRoles::One(all[i])));
                        }
                    }
                }
                PlayerRoles::Zero => {}
            }
        }

        // Steal is allowed if the player has a Captain role and
        // the target player does not have a Captain or Ambassador role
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
        if self.players[active].roles == PlayerRoles::Zero {
            panic!("active player is dead");
        }

        // If being couped, must flip role
        match (self.couped, action) {
            (Some(_), Action::FlipRole(_)) => {}
            (Some(_), _) => {
                panic!("expected flip role action");
            }
            (None, Action::FlipRole(_)) => {
                panic!("unexpected flip role action");
            }
            (None, _) => {}
        }

        // If 10+ coins, action must be coup
        if self.players[active].coins >= 10 && self.couped.is_none() {
            match action {
                Action::Coup(_) => {}
                _ => {
                    panic!("must coup with 10+ coins");
                }
            }
        }

        match action {
            Action::Income => {
                self.players[active].coins += 1;
            }
            Action::ForeignAid => {
                let mut opponent_duke = false;
                for (i, p) in self.players.iter().enumerate() {
                    if i != active && p.roles.has(Role::Duke) {
                        opponent_duke = true;
                    }
                }
                if !opponent_duke {
                    self.players[active].coins += 2;
                }
            }
            Action::Coup(p_idx) => {
                let p_idx = p_idx as usize;
                if p_idx >= PLAYER_COUNT {
                    panic!("player index out of bounds");
                }
                if self.players[active].coins < 7 {
                    panic!("must have 7+ coins to coup");
                }
                self.players[active].coins -= 7;
                self.couped = Some(p_idx as u8);
            }
            Action::Tax => {
                if !self.players[active].roles.has(Role::Duke) {
                    panic!("must have Duke role to tax");
                }
                self.players[active].coins += 3;
            }
            Action::Assassinate(p_idx) => {
                if !self.players[active].roles.has(Role::Assassin) {
                    panic!("must have Assassin role to assassinate");
                }
                let p_idx = p_idx as usize;
                if p_idx >= PLAYER_COUNT {
                    panic!("player index out of bounds");
                }
                if self.players[active].coins < 3 {
                    panic!("must have 3+ coins to assassinate");
                }
                self.players[active].coins -= 3;
                if !self.players[p_idx].roles.has(Role::Contessa) {
                    self.couped = Some(p_idx as u8);
                }
            }
            Action::Exchange(roles) => {
                if !self.players[active].roles.has(Role::Ambassador) {
                    panic!("must have Ambassador role to exchange");
                }
                // Assert that the right number of roles are being set
                match (roles, self.players[active].roles) {
                    (PlayerRoles::Two(new1, new2), PlayerRoles::Two(old1, old2)) => {
                        let mut all = [Role::Ambassador; ROLE_POOL_COUNT + 2];
                        for i in 0..ROLE_POOL_COUNT {
                            all[i] = self.role_pool[i];
                        }
                        all[ROLE_POOL_COUNT] = old1;
                        all[ROLE_POOL_COUNT + 1] = old2;
                        let idx1 = match all.iter().position(|&r| r == new1) {
                            Some(idx) => idx,
                            None => panic!("new role not in pool"),
                        };
                        let idx2 = match all
                            .iter()
                            .enumerate()
                            .position(|(i, &r)| i != idx1 && r == new2)
                        {
                            Some(idx) => idx,
                            None => panic!("new role not in pool"),
                        };
                        let mut ptr = 0;
                        for i in 0..ROLE_POOL_COUNT + 2 {
                            if i != idx1 && i != idx2 {
                                self.role_pool[ptr] = all[i];
                                ptr += 1;
                            }
                        }
                        assert!(ptr == ROLE_POOL_COUNT);
                        self.role_pool.sort();
                        self.players[active].roles = PlayerRoles::new_two(all[idx1], all[idx2]);
                    }
                    (PlayerRoles::One(new), PlayerRoles::One(old)) => {
                        let mut all = [Role::Ambassador; ROLE_POOL_COUNT + 1];
                        for i in 0..ROLE_POOL_COUNT {
                            all[i] = self.role_pool[i];
                        }
                        all[ROLE_POOL_COUNT] = old;
                        let idx = match all.iter().position(|&r| r == new) {
                            Some(idx) => idx,
                            None => panic!("new role not in pool"),
                        };
                        let mut ptr = 0;
                        for i in 0..ROLE_POOL_COUNT + 1 {
                            if i != idx {
                                self.role_pool[ptr] = all[i];
                                ptr += 1;
                            }
                        }
                        assert!(ptr == ROLE_POOL_COUNT);
                        self.role_pool.sort();
                        self.players[active].roles = PlayerRoles::One(all[idx]);
                    }
                    (PlayerRoles::Zero, PlayerRoles::Zero) => {
                        panic!("this shouldn't happen");
                    }
                    _ => {
                        panic!("mismatched number of roles");
                    }
                }
                self.players[active].roles = roles;
            }
            Action::Steal(p_idx) => {
                if !self.players[active].roles.has(Role::Captain) {
                    panic!("must have Captain role to steal");
                }
                let p_idx = p_idx as usize;
                if p_idx >= PLAYER_COUNT {
                    panic!("player index out of bounds");
                }
                if !(self.players[p_idx].roles.has(Role::Captain)
                    || self.players[p_idx].roles.has(Role::Ambassador))
                {
                    let stolen = min(2, self.players[p_idx].coins);
                    self.players[p_idx].coins -= stolen;
                    self.players[active].coins += stolen;
                }
            }
            Action::FlipRole(role_idx) => {
                let p_idx = match self.couped {
                    Some(idx) => idx as usize,
                    None => panic!("not being couped"),
                };
                if p_idx >= PLAYER_COUNT {
                    panic!("player index out of bounds");
                }
                let role_idx = role_idx as usize;
                if role_idx >= ROLE_POOL_COUNT {
                    panic!("role index out of bounds");
                }
                match self.players[p_idx].roles {
                    PlayerRoles::Two(r0, r1) => {
                        assert!(role_idx == 0 || role_idx == 1);
                        let new_role = if role_idx == 0 { r1 } else { r0 };
                        self.players[p_idx].roles = PlayerRoles::One(new_role);
                    }
                    PlayerRoles::One(_) => {
                        assert!(role_idx == 0);
                        self.players[p_idx].roles = PlayerRoles::Zero;
                    }
                    PlayerRoles::Zero => {
                        panic!("player is already dead");
                    }
                }
                self.couped = None;
            }
        }
        let mut new_active = (active + 1) % PLAYER_COUNT;
        while self.players[new_active].roles == PlayerRoles::Zero {
            new_active = (new_active + 1) % PLAYER_COUNT;
        }
        self.active = new_active as u8;
    }
}
