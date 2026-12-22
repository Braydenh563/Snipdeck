//! Which items were used in which program, so the Picker can list them first there. Holds
//! program file names and item ids only, never anything an item says.

use serde::{Deserialize, Serialize};
use snipdeck_core::ItemId;
use uuid::Uuid;

/// Programs remembered; the one used longest ago is forgotten first.
pub const MAX_APPS: usize = 32;
/// Items remembered per program.
pub const MAX_ITEMS: usize = 8;

/// Names Windows gives that stand for many programs: every Store app's frame, and a program that
/// may not be read. A list kept under one of them would be shown in the wrong program.
const SHARED_NAMES: [&str; 2] = ["applicationframehost.exe", "unknown app"];

/// The items last used in one program.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppUse {
    /// The program's file name, lower case (`outlook.exe`).
    pub app: String,
    /// Item ids, used last first.
    pub items: Vec<String>,
}

/// Records that `item` was used in the program `app`.
pub fn note(all: &mut Vec<AppUse>, app: &str, item: ItemId) {
    let app = app.to_lowercase();
    if app.is_empty() || SHARED_NAMES.contains(&app.as_str()) {
        return;
    }
    let id = Uuid::from(item).to_string();
    let mut used = match all.iter().position(|u| u.app == app) {
        Some(n) => all.remove(n),
        None => AppUse {
            app,
            items: Vec::new(),
        },
    };
    used.items.retain(|i| *i != id);
    used.items.insert(0, id);
    used.items.truncate(MAX_ITEMS);
    all.insert(0, used);
    all.truncate(MAX_APPS);
}

/// The items used in the program `app`, used last first.
#[must_use]
pub fn items_for(all: &[AppUse], app: &str) -> Vec<ItemId> {
    let app = app.to_lowercase();
    all.iter()
        .find(|u| u.app == app)
        .map(|u| parsed(&u.items))
        .unwrap_or_default()
}

/// The ids of a stored list, each once; what is not an id is skipped.
fn parsed(items: &[String]) -> Vec<ItemId> {
    let mut ids: Vec<ItemId> = Vec::new();
    for id in items.iter().filter_map(|i| Uuid::parse_str(i).ok()) {
        let id = ItemId::from_uuid(id);
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    ids
}

/// Cuts a list read from a file to what [`note`] keeps: its sizes, and each item once.
pub fn bound(all: &mut Vec<AppUse>) {
    all.truncate(MAX_APPS);
    for used in all {
        used.items = parsed(&used.items)
            .into_iter()
            .take(MAX_ITEMS)
            .map(|id| Uuid::from(id).to_string())
            .collect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u128) -> ItemId {
        ItemId::from_uuid(Uuid::from_u128(n))
    }

    #[test]
    fn each_program_keeps_its_own_items_used_last_first() {
        let mut all = Vec::new();
        note(&mut all, "OUTLOOK.EXE", id(1));
        note(&mut all, "code.exe", id(2));
        note(&mut all, "outlook.exe", id(3));
        note(&mut all, "Outlook.exe", id(1));
        assert_eq!(items_for(&all, "outlook.exe"), [id(1), id(3)]);
        assert_eq!(items_for(&all, "CODE.EXE"), [id(2)]);
        assert_eq!(items_for(&all, "notepad.exe"), []);
    }

    #[test]
    fn what_is_kept_is_bounded_and_the_program_used_longest_ago_goes_first() {
        let mut all = Vec::new();
        for n in 0..20 {
            note(&mut all, "a.exe", id(n));
        }
        assert_eq!(items_for(&all, "a.exe").len(), MAX_ITEMS);
        assert_eq!(items_for(&all, "a.exe")[0], id(19));
        for n in 0..MAX_APPS {
            note(&mut all, &format!("p{n}.exe"), id(1));
        }
        assert_eq!(all.len(), MAX_APPS);
        assert_eq!(items_for(&all, "a.exe"), []);
    }

    #[test]
    fn a_damaged_entry_is_skipped_and_a_nameless_program_is_not_kept() {
        let mut all = vec![AppUse {
            app: "a.exe".into(),
            items: vec!["nonsense".into(), Uuid::from_u128(5).to_string()],
        }];
        assert_eq!(items_for(&all, "a.exe"), [id(5)]);
        note(&mut all, "", id(1));
        assert_eq!(all.len(), 1);
    }

    #[test]
    fn an_item_listed_twice_in_a_hand_edited_file_is_listed_once() {
        let one = Uuid::from_u128(0xab).to_string();
        let mut all = vec![AppUse {
            app: "a.exe".into(),
            items: vec![
                one.clone(),
                one.to_uppercase(),
                Uuid::from_u128(2).to_string(),
                one,
            ],
        }];
        assert_eq!(items_for(&all, "a.exe"), [id(0xab), id(2)]);
        bound(&mut all);
        assert_eq!(all[0].items.len(), 2);
    }

    #[test]
    fn a_name_that_stands_for_many_programs_is_not_kept() {
        let mut all = Vec::new();
        note(&mut all, "unknown app", id(1));
        note(&mut all, "ApplicationFrameHost.exe", id(1));
        assert_eq!(all, []);
    }
}
