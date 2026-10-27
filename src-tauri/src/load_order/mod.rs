use serde::{Deserialize, Serialize};

pub mod sort_load_order;

#[derive(Clone, Deserialize, Serialize)]
pub struct SortItem {
    pub id: String,
    pub name: String,
    pub requires: Vec<String>,
}

pub fn alphabetical(items: &[SortItem]) -> Vec<SortItem> {
    let mut sorted = items.to_vec();
    sorted.sort_by_cached_key(|item| item.name.to_lowercase());
    sorted
}

pub fn respect_requirements(mut items: Vec<SortItem>) -> Vec<SortItem> {
    let limit = items.len() * items.len() + 1;
    for _ in 0..limit {
        let Some((from, to)) = first_violation(&items) else {
            break;
        };
        let requirement = items.remove(from);
        items.insert(to, requirement);
    }
    items
}

fn first_violation(items: &[SortItem]) -> Option<(usize, usize)> {
    for (index, item) in items.iter().enumerate() {
        for required in &item.requires {
            let Some(position) = items.iter().position(|candidate| &candidate.id == required)
            else {
                continue;
            };
            if position > index {
                return Some((position, index));
            }
        }
    }
    None
}
