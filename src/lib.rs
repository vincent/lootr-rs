#![doc = include_str!("../README.md")]

pub mod drops;
pub mod error;
pub mod item;
mod tests;

use ascii_tree::{
    write_tree,
    Tree::{Leaf, Node},
};
use rand::{seq::IndexedRandom, Rng, SeedableRng};
use rand_chacha::ChaCha20Rng;
use std::{collections::BTreeMap, fmt};

pub use crate::error::LootrError;

use crate::{
    drops::Drop,
    item::{Item, Modifier},
};

pub const ROOT: Option<&str> = None;
const SEPARATOR: char = '/';

pub struct Lootr<'a> {
    items: Vec<Item<'a>>,
    branchs: BTreeMap<&'a str, Lootr<'a>>,
    modifiers: Vec<Modifier>,
}

impl<'a> Default for Lootr<'a> {
    fn default() -> Self {
        Self::new()
    }
}

impl<'a> fmt::Display for Lootr<'a> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write_tree(f, &self.fmt_node("ROOT"))
    }
}

impl<'a> Lootr<'a> {
    /// Create a new lootbag
    ///
    pub fn new() -> Self {
        Self::from(vec![])
    }

    /// Create a new lootbag from given items
    ///
    pub fn from(items: Vec<Item<'a>>) -> Self {
        Self {
            items,
            branchs: BTreeMap::new(),
            modifiers: vec![],
        }
    }

    /// Return this lootbag branchs
    ///
    pub fn branchs(&self) -> &BTreeMap<&str, Lootr<'a>> {
        &self.branchs
    }

    /// Return this lootbag items (at this level)
    ///
    pub fn items(&self) -> &Vec<Item<'a>> {
        &self.items
    }

    /// Return this lootbag items count (at this level)
    ///
    pub fn self_count(&self) -> usize {
        self.items.len()
    }

    /// Return this lootbag items count (including any sublevel)
    ///
    pub fn all_count(&self) -> usize {
        self.all_items().len()
    }

    /// Add an item at this level
    ///
    /// Returns the current lootbag
    ///
    pub fn add(&mut self, item: Item<'a>) -> &mut Self {
        self.items.push(item);

        self
    }

    /// Add an item in the given branch
    ///
    /// Returns the current lootbag, or [`LootrError::BranchNotFound`]
    /// if the path does not exist.
    ///
    /// ```
    /// use lootr::{Lootr, item::Item};
    ///
    /// let mut loot = Lootr::new();
    /// loot.add_branch("weapons", Lootr::new());
    ///
    /// loot.add_in(Item::an("Uzi"), "weapons").unwrap();
    /// assert_eq!(loot.all_count(), 1);
    ///
    /// assert!(loot.add_in(Item::an("Uzi"), "missing").is_err());
    /// ```
    pub fn add_in(&mut self, item: Item<'a>, path: &str) -> Result<&mut Self, LootrError> {
        self.branch_mut(path)?.add(item);

        Ok(self)
    }

    /// Returns a mutable reference to the branch at the given path.
    ///
    /// Returns [`LootrError::BranchNotFound`] if the branch does not exist.
    ///
    /// ```
    /// use lootr::{Lootr, LootrError};
    ///
    /// let mut loot = Lootr::new();
    /// loot.add_branch("weapons", Lootr::new());
    ///
    /// assert!(loot.branch_mut("weapons").is_ok());
    /// assert_eq!(
    ///     loot.branch_mut("armor").err(),
    ///     Some(LootrError::BranchNotFound("armor".to_string()))
    /// );
    /// ```
    pub fn branch_mut(&mut self, path: &str) -> Result<&mut Lootr<'a>, LootrError> {
        let cname = path.trim_matches(SEPARATOR);
        if cname.is_empty() {
            return Err(LootrError::BranchNotFound(path.to_string()));
        }

        let mut current = self;
        for segment in cname.split(SEPARATOR) {
            current = current
                .branchs
                .get_mut(segment)
                .ok_or_else(|| LootrError::BranchNotFound(path.to_string()))?;
        }

        Ok(current)
    }

    /// Returns a reference to the branch at the given path.
    ///
    /// Returns [`LootrError::BranchNotFound`] if the branch does not exist.
    ///
    /// ```
    /// use lootr::{Lootr, item::Item};
    ///
    /// let mut loot = Lootr::new();
    /// loot.add_branch("weapons", Lootr::from(vec![Item::an("Uzi")]));
    ///
    /// assert_eq!(loot.branch("weapons").unwrap().self_count(), 1);
    /// assert!(loot.branch("weapons/deadly").is_err());
    /// ```
    pub fn branch(&self, path: &str) -> Result<&Lootr<'a>, LootrError> {
        let cname = path.trim_matches(SEPARATOR);
        if cname.is_empty() {
            return Err(LootrError::BranchNotFound(path.to_string()));
        }

        let mut current = self;
        for segment in cname.split(SEPARATOR) {
            current = current
                .branchs
                .get(segment)
                .ok_or_else(|| LootrError::BranchNotFound(path.to_string()))?;
        }

        Ok(current)
    }

    /// Add a branch, return self (the owner)
    ///
    pub fn add_branch(&mut self, path: &'a str, branch: Lootr<'a>) -> &mut Self {
        self.branchs.insert(path, branch);
        self
    }

    /// Return all items in the current and nested branchs
    ///
    pub fn all_items(&self) -> Vec<Item<'a>> {
        let mut bag = vec![];

        bag.append(&mut self.items.clone());

        for b in self.branchs.values() {
            bag.append(&mut b.all_items().to_vec());
        }

        bag
    }

    /// Add a modifier
    ///
    pub fn add_modifier(&mut self, modifier: Modifier) -> &mut Self {
        self.modifiers.push(modifier);
        self
    }

    /// Pick a random item from the specified branch
    ///
    /// Returns `Ok(Some(Item))`, `Ok(None)` if nothing was picked, or
    /// [`LootrError::BranchNotFound`] if `catalog_path` does not exist.
    ///
    /// ```
    /// use lootr::{Lootr, ROOT, item::Item};
    ///
    /// let loot = Lootr::from(vec![Item::a("Staff")]);
    ///
    /// let item = loot.roll(ROOT, 0, 1.0).unwrap();
    /// assert_eq!(item.unwrap().name, "Staff");
    ///
    /// assert!(loot.roll(Some("missing"), 0, 1.0).is_err());
    /// ```
    pub fn roll(
        &self,
        catalog_path: Option<&str>,
        nesting: i16,
        threshold: f32,
    ) -> Result<Option<&Item<'a>>, LootrError> {
        self.roll_seeded(
            catalog_path,
            nesting,
            threshold,
            &mut ChaCha20Rng::from_os_rng(),
        )
    }

    /// Pick a random item from the specified branch, given a PRNG
    ///
    /// Returns `Ok(Some(Item))`, `Ok(None)` if nothing was picked, or
    /// [`LootrError::BranchNotFound`] if `catalog_path` does not exist.
    ///
    pub fn roll_seeded<R>(
        &self,
        catalog_path: Option<&str>,
        nesting: i16,
        threshold: f32,
        rng: &mut R,
    ) -> Result<Option<&Item<'a>>, LootrError>
    where
        R: Rng + ?Sized,
    {
        let branch = match catalog_path {
            None => self,
            Some(path) => self.branch(path)?,
        };

        Ok(branch.random_pick(nesting, threshold, rng))
    }

    /// Pick a random item anywhere in that branch
    ///
    /// Returns `Some(Item)` or `None`
    ///
    pub fn roll_any(&self) -> Option<&Item<'a>> {
        self.random_pick(i16::MAX, 1.0, &mut ChaCha20Rng::from_os_rng())
    }

    /// Roll against a looting table
    ///
    /// Returns a vec of Item, or [`LootrError::BranchNotFound`] if a
    /// drop targets a path that does not exist.
    ///
    pub fn loot(&self, drops: &[Drop]) -> Result<Vec<Item<'a>>, LootrError> {
        self.loot_seeded(drops, &mut ChaCha20Rng::from_os_rng())
    }

    /// Roll against a looting table, given a PRNG
    ///
    /// Returns a vec of Item, or [`LootrError::BranchNotFound`] if a
    /// drop targets a path that does not exist.
    ///
    pub fn loot_seeded<R>(&self, drops: &[Drop], rng: &mut R) -> Result<Vec<Item<'a>>, LootrError>
    where
        R: Rng + ?Sized,
    {
        let mut rewards: Vec<Item> = vec![];

        for d in drops {
            let Some(item) = self.roll_seeded(d.path, d.depth, d.luck, rng)? else {
                continue;
            };

            let citem: Item = item.clone();
            let stack_max = rng.random_range(d.stack.clone());

            rewards.append(
                &mut (0..stack_max)
                    .map(|_| {
                        if !self.modifiers.is_empty() && d.modify {
                            let modifier = self.modifiers.choose(rng).unwrap();
                            modifier(citem.clone())
                        } else {
                            citem.clone()
                        }
                    })
                    .collect::<Vec<Item>>(),
            );
        }

        Ok(rewards)
    }

    fn random_pick<R>(&self, nesting: i16, threshold: f32, rng: &mut R) -> Option<&Item<'a>>
    where
        R: Rng + ?Sized,
    {
        let mut bag = vec![];

        if let Some(item) = self.items.choose(rng) {
            if rng.random::<f32>() < threshold {
                bag.push(item);
            }
        }

        for b in self.branchs.values() {
            let decrease: f32 = rng.random_range(0.0001..1.0);
            let new_threshold = (threshold * decrease).clamp(0.0, 1.0);
            let new_threshold = (new_threshold * 100.0).round() / 100.0;

            if nesting > 0 {
                if let Some(item) = b.random_pick(nesting - 1, new_threshold, rng) {
                    bag.push(item);
                }
            }
        }

        bag.choose(rng).copied()
    }

    fn fmt_node(&self, name: &str) -> ascii_tree::Tree {
        let mut children: Vec<ascii_tree::Tree> = vec![];

        children.push(Leaf(
            self.items()
                .iter()
                .map(|item| format!("{}", item))
                .collect(),
        ));

        let mut branchs: Vec<ascii_tree::Tree> = self
            .branchs()
            .iter()
            .map(|(&name, branch)| branch.fmt_node(name))
            .collect();
        children.append(&mut branchs);

        Node(String::from(name), children)
    }
}

#[macro_export]
macro_rules! a {
    ( $x:expr ) => {
        Item::name($x)
    };
}

#[macro_export]
macro_rules! bag {

    // ($(@ $b1:ident $($i1:ident $($a1:ident = $v1:expr) *;),* $(@$tail:meta |),* |)*) => {
    // ($(@ $branch:ident $($item:ident $($a1:ident = $v1:expr) *,);* |)*) => { // OK
    // ($(@ $branch:ident $($item:ident $($a1:ident = $v1:expr) *,);* $(@ $b2:ident $($i2:ident $($a2:ident = $v2:expr) *,);* |)* |)*) => { // OK
    ($
        (@ $b1:ident $($i1:ident $($a1:ident = $v1:expr) *,)*
            $(@ $b2:ident $($i2:ident $($a2:ident = $v2:expr) *,)*
                $(@ $b3:ident $($i3:ident $($a3:ident = $v3:expr) *,)*
                .)*
            .)*
        .)*
    ) => {
        {
            let mut loot = Lootr::new();

            $( // for each $b1
                let mut b1 = Lootr::new();

                $( // for each $i1
                    let mut i1 = Item::named(stringify!($i1));
                    $( // for each $a1
                        i1.set_prop(stringify!($a1), stringify!($v1));
                    )*
                    b1.add(i1);
                )*

                $( // for each $b2
                    let mut b2 = Lootr::new();

                    $( // for each $i1
                        let mut i2 = Item::named(stringify!($i2));
                        $( // for each $a1
                            i2.set_prop(stringify!($a2), stringify!($v2));
                        )*
                        b2.add(i2);
                    )*

                    $( // for each $b3
                        let mut b3 = Lootr::new();

                        $( // for each $i3

                            let mut i3 = Item::named(stringify!($i3));
                            $( // for each $a3
                                i3.set_prop(stringify!($a3), stringify!($v3));
                            )*
                            b3.add(i3);
                        )*

                        b2.add_branch(stringify!($b3), b3);
                    )*
                    b1.add_branch(stringify!($b2), b2);
                )*
                loot.add_branch(stringify!($b1), b1);
            )*

            loot
        }
    };

    ($e:expr, $($es:expr),+) => {
        println("recursiooooooonnnn !!");
    };
}
