//! Where the CLI puts a card (spec 0140 P2): in a named area, created at the
//! right of the board when missing, or below the board. Same geometry as the
//! Workspace (absolute coordinates, `hierarchy.ts` padding).
use crate::board::{Board, Item};

const CARD: (f64, f64) = (220., 104.);
const AREA: (f64, f64) = (580., 350.);
const PAD: f64 = 16.;
const HEADER: f64 = 52.;
const GAP: f64 = 16.;
const AREA_COLORS: [&str; 4] = ["blue", "purple", "green", "orange"];

fn right(board: &Board) -> f64 {
    board
        .items
        .iter()
        .map(|i| i.x + i.width)
        .fold(f64::NEG_INFINITY, f64::max)
}

fn bottom(board: &Board) -> f64 {
    board
        .items
        .iter()
        .map(|i| i.y + i.height)
        .fold(f64::NEG_INFINITY, f64::max)
}

fn overlaps(item: &Item, x: f64, y: f64) -> bool {
    x < item.x + item.width
        && x + CARD.0 > item.x
        && y < item.y + item.height
        && y + CARD.1 > item.y
}

/// The area labelled `label` (case and spaces ignored), created when missing.
pub fn area(board: &mut Board, label: &str) -> String {
    let wanted = label.trim().to_lowercase();
    if let Some(found) = board
        .items
        .iter()
        .find(|i| i.kind == "area" && i.label.trim().to_lowercase() == wanted)
    {
        return found.id.clone();
    }
    let areas = board.items.iter().filter(|i| i.kind == "area").count();
    let x = if board.items.is_empty() {
        0.
    } else {
        right(board) + 80.
    };
    let id = uuid::Uuid::new_v4().to_string();
    board.items.push(Item {
        id: id.clone(),
        kind: "area".into(),
        x,
        y: 0.,
        width: AREA.0,
        height: AREA.1,
        color: AREA_COLORS[areas % AREA_COLORS.len()].into(),
        label: label.trim().chars().take(1000).collect(),
        progress: 0,
        parent_id: None,
        note_id: None,
        note_path: None,
    });
    id
}

/// A free spot for a card: the next cell of the area's grid (growing the area
/// to fit), or the first free column below the board.
fn spot(board: &mut Board, parent: Option<&str>) -> (f64, f64) {
    let Some(parent) = parent else {
        let y = if board.items.is_empty() {
            0.
        } else {
            bottom(board) + 60.
        };
        return (0., y);
    };
    let area = board.items.iter().find(|i| i.id == parent).cloned();
    let Some(area) = area else { return (0., 0.) };
    let columns = (((area.width - 2. * PAD + GAP) / (CARD.0 + GAP)).floor() as usize).max(1);
    let siblings: Vec<Item> = board
        .items
        .iter()
        .filter(|i| i.parent_id.as_deref() == Some(parent))
        .cloned()
        .collect();
    let (x, y) = (0..)
        .map(|n| {
            (
                area.x + PAD + (n % columns) as f64 * (CARD.0 + GAP),
                area.y + HEADER + (n / columns) as f64 * (CARD.1 + GAP),
            )
        })
        .find(|(x, y)| !siblings.iter().any(|s| overlaps(s, *x, *y)))
        .unwrap_or((area.x + PAD, area.y + HEADER));
    if let Some(a) = board.items.iter_mut().find(|i| i.id == parent) {
        a.height = a.height.max(y + CARD.1 + PAD - a.y);
    }
    (x, y)
}

/// Adds a card for the note; returns its item id.
pub fn add_card(board: &mut Board, note_id: &str, note_path: &str, area: Option<&str>) -> String {
    let parent = area.map(|label| self::area(board, label));
    let (x, y) = spot(board, parent.as_deref());
    let id = uuid::Uuid::new_v4().to_string();
    board.items.push(Item {
        id: id.clone(),
        kind: "card".into(),
        x,
        y,
        width: CARD.0,
        height: CARD.1,
        color: "neutral".into(),
        label: String::new(),
        progress: 0,
        parent_id: parent,
        note_id: Some(note_id.into()),
        note_path: Some(note_path.into()),
    });
    id
}

/// Moves the note's card into the area, or adds one when the note has none.
pub fn move_card(board: &mut Board, note_id: &str, note_path: &str, area: &str) {
    let parent = self::area(board, area);
    let Some(index) = board
        .items
        .iter()
        .position(|i| i.kind == "card" && i.note_id.as_deref() == Some(note_id))
    else {
        add_card(board, note_id, note_path, Some(area));
        return;
    };
    if board.items[index].parent_id.as_deref() == Some(parent.as_str()) {
        return;
    }
    // Out of the old area first, so the grid search does not count it.
    board.items[index].parent_id = None;
    let (x, y) = spot(board, Some(&parent));
    let card = &mut board.items[index];
    card.parent_id = Some(parent);
    card.x = x;
    card.y = y;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cards_fill_the_area_grid_and_the_area_grows() {
        let mut board = Board::default();
        for n in 0..5 {
            add_card(&mut board, &format!("n{n}"), "notes/a.md", Some("Coxinha"));
        }
        let areas: Vec<_> = board.items.iter().filter(|i| i.kind == "area").collect();
        assert_eq!(areas.len(), 1);
        let area = areas[0].clone();
        let cards: Vec<_> = board.items.iter().filter(|i| i.kind == "card").collect();
        for (i, a) in cards.iter().enumerate() {
            assert_eq!(a.parent_id.as_deref(), Some(area.id.as_str()));
            assert!(a.x >= area.x && a.y >= area.y + HEADER);
            assert!(a.y + a.height <= area.y + area.height, "card {i} fits");
            for b in &cards[i + 1..] {
                assert!(!overlaps(b, a.x, a.y), "cards do not overlap");
            }
        }
    }

    #[test]
    fn a_second_area_goes_to_the_right_and_names_match_loosely() {
        let mut board = Board::default();
        add_card(&mut board, "n1", "notes/a.md", Some("Platform"));
        add_card(&mut board, "n2", "notes/b.md", Some(" platform "));
        add_card(&mut board, "n3", "notes/c.md", Some("Contact"));
        let areas: Vec<_> = board.items.iter().filter(|i| i.kind == "area").collect();
        assert_eq!(areas.len(), 2);
        assert!(areas[1].x >= areas[0].x + areas[0].width);
    }

    #[test]
    fn moving_a_card_changes_its_area() {
        let mut board = Board::default();
        add_card(&mut board, "n1", "notes/a.md", Some("Doing"));
        move_card(&mut board, "n1", "notes/a.md", "Waiting on you");
        let card = board.items.iter().find(|i| i.kind == "card").unwrap();
        let area = board
            .items
            .iter()
            .find(|i| Some(&i.id) == card.parent_id.as_ref())
            .unwrap();
        assert_eq!(area.label, "Waiting on you");
        assert!(card.x >= area.x && card.y >= area.y);
    }
}
