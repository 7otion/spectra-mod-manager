use std::collections::HashMap;

use serde::{Deserialize, Serialize};

pub mod sort_load_order;

#[derive(Clone, Deserialize, Serialize)]
pub struct SortItem {
    pub id: String,
    pub name: String,
    pub requires: Vec<String>,
}

struct RequirementOrder<'a> {
    items: &'a [SortItem],
    index_of: HashMap<&'a str, usize>,
    visits: Vec<Visit>,
    order: Vec<usize>,
}

#[derive(Clone, Copy, PartialEq)]
enum Visit {
    Unseen,
    Placing,
    Placed,
}

pub fn alphabetical(items: &[SortItem]) -> Vec<SortItem> {
    let mut sorted = items.to_vec();
    sorted.sort_by_cached_key(|item| item.name.to_lowercase());
    sorted
}

pub fn respect_requirements(items: Vec<SortItem>) -> Vec<SortItem> {
    let order = RequirementOrder::of(&items);
    let mut slots: Vec<Option<SortItem>> = items.into_iter().map(Some).collect();
    order
        .into_iter()
        .filter_map(|index| slots[index].take())
        .collect()
}

impl<'a> RequirementOrder<'a> {
    fn of(items: &'a [SortItem]) -> Vec<usize> {
        let mut index_of = HashMap::with_capacity(items.len());
        for (index, item) in items.iter().enumerate() {
            index_of.entry(item.id.as_str()).or_insert(index);
        }
        let mut walk = Self {
            items,
            index_of,
            visits: vec![Visit::Unseen; items.len()],
            order: Vec::with_capacity(items.len()),
        };
        for index in 0..items.len() {
            walk.place(index);
        }
        walk.order
    }

    fn place(&mut self, index: usize) {
        if self.visits[index] != Visit::Unseen {
            return;
        }
        self.visits[index] = Visit::Placing;
        for required in &self.items[index].requires {
            if let Some(&requirement) = self.index_of.get(required.as_str()) {
                self.place(requirement);
            }
        }
        self.visits[index] = Visit::Placed;
        self.order.push(index);
    }
}
