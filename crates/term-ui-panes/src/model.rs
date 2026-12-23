//! What the panes do to their tree and how their views are measured, apart from the views, so that tests reach it.

use ide_layout::panes::{PaneTree, Place, Side, SplitId};

pub(crate) fn split(tree: &mut PaneTree<u64>, side: Side, id: u64) {
    if tree.is_zoomed() {
        let active = tree.active();
        tree.toggle_zoom(active);
    }
    let pane = match tree.focused() {
        Some(anchor) => tree.insert(
            id,
            Place::Beside {
                anchor,
                side,
                companion: false,
            },
        ),
        None => tree.insert(id, Place::Active),
    };
    tree.set_active(pane);
}

/// Makes the pane of session `id` the active one; whether that changed which one is.
pub(crate) fn focus(tree: &mut PaneTree<u64>, id: u64) -> bool {
    match tree.pane_of(id) {
        Some(pane) if pane != tree.active() => {
            tree.set_active(pane);
            true
        }
        _ => false,
    }
}

pub(crate) fn toggle_zoom(tree: &mut PaneTree<u64>) {
    let active = tree.active();
    tree.toggle_zoom(active);
}

pub(crate) fn equalize(tree: &mut PaneTree<u64>) {
    let splits: Vec<(SplitId, usize)> = tree
        .root()
        .splits()
        .iter()
        .map(|split| (split.id(), split.children().len()))
        .collect();
    for (id, parts) in splits {
        #[expect(clippy::cast_precision_loss, reason = "a split has a handful of parts")]
        let share = 1.0 / parts.max(1) as f64;
        tree.set_shares(id, &vec![share; parts]);
    }
}

/// `None` when `lengths` cannot stand for the `parts` the split holds.
pub(crate) fn shares_of(lengths: &[f64], parts: usize) -> Option<Vec<f64>> {
    let total: f64 = lengths.iter().sum();
    if total <= 0.0 || lengths.len() != parts {
        return None;
    }
    Some(lengths.iter().map(|length| length / total).collect())
}

pub(crate) fn divider_positions(shares: &[f64], children: usize, length: f64, thickness: f64) -> Vec<f64> {
    let dividers = children.saturating_sub(1);
    #[expect(clippy::cast_precision_loss, reason = "a split has a handful of parts")]
    let room = (length - thickness * dividers as f64).max(0.0);
    let mut position = 0.0;
    shares
        .iter()
        .take(dividers)
        .map(|share| {
            position += share * room;
            let at = position;
            position += thickness;
            at
        })
        .collect()
}

pub(crate) fn opacity(tree: &PaneTree<u64>, id: u64) -> f64 {
    let several = tree.is_split() && !tree.is_zoomed();
    if !several || Some(id) == tree.focused() {
        1.0
    } else {
        super::DIMMED
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one() -> PaneTree<u64> {
        let mut tree = PaneTree::new();
        tree.insert(1, Place::Active);
        tree
    }

    fn close(a: &[f64], b: &[f64]) -> bool {
        a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-9)
    }

    #[test]
    fn a_split_puts_the_new_session_beside_the_focused_one_and_focuses_it() {
        let mut tree = one();
        split(&mut tree, Side::Right, 2);
        assert_eq!(tree.documents(), [1, 2]);
        assert_eq!(tree.focused(), Some(2));
        split(&mut tree, Side::Below, 3);
        assert_eq!(tree.documents(), [1, 2, 3]);
        assert_eq!(tree.focused(), Some(3));
        assert!(tree.is_split());
    }

    #[test]
    fn a_split_of_a_zoomed_tab_shows_all_panes_again() {
        let mut tree = one();
        split(&mut tree, Side::Below, 2);
        toggle_zoom(&mut tree);
        assert!(tree.is_zoomed());
        split(&mut tree, Side::Below, 3);
        assert!(!tree.is_zoomed());
        assert_eq!(tree.focused(), Some(3));
        toggle_zoom(&mut tree);
        toggle_zoom(&mut tree);
        assert!(!tree.is_zoomed());
    }

    #[test]
    fn focusing_tells_whether_the_active_pane_changed() {
        let mut tree = one();
        split(&mut tree, Side::Right, 2);
        assert!(focus(&mut tree, 1));
        assert_eq!(tree.focused(), Some(1));
        assert!(!focus(&mut tree, 1), "already active");
        assert!(!focus(&mut tree, 99), "not in the tab");
    }

    #[test]
    fn equalizing_gives_every_part_the_same_share() {
        let mut tree = one();
        split(&mut tree, Side::Right, 2);
        split(&mut tree, Side::Right, 3);
        let id = tree.root().splits()[0].id();
        assert!(tree.set_shares(id, &[0.6, 0.3, 0.1]));
        equalize(&mut tree);
        let third = 1.0 / 3.0;
        assert!(close(tree.root().splits()[0].shares(), &[third, third, third]));
    }

    #[test]
    fn shares_come_from_the_lengths_unless_they_do_not_fit_the_split() {
        assert!(close(&shares_of(&[300.0, 100.0], 2).unwrap_or_default(), &[0.75, 0.25]));
        assert_eq!(shares_of(&[0.0, 0.0], 2), None, "a split not laid out yet");
        assert_eq!(shares_of(&[100.0], 2), None);
    }

    #[test]
    fn dividers_sit_at_the_shares_of_the_room_they_leave() {
        assert!(close(&divider_positions(&[0.5, 0.5], 2, 101.0, 1.0), &[50.0]));
        assert!(close(
            &divider_positions(&[0.25, 0.25, 0.5], 3, 102.0, 1.0),
            &[25.0, 51.0]
        ));
        assert!(divider_positions(&[1.0], 1, 100.0, 1.0).is_empty());
        assert!(
            close(&divider_positions(&[0.5, 0.5], 2, 0.5, 1.0), &[0.0]),
            "no room left"
        );
    }

    #[test]
    fn only_panes_without_the_focus_are_dimmed_and_only_while_several_show() {
        let mut tree = one();
        assert!((opacity(&tree, 1) - 1.0).abs() < f64::EPSILON);
        split(&mut tree, Side::Right, 2);
        assert!((opacity(&tree, 2) - 1.0).abs() < f64::EPSILON);
        assert!((opacity(&tree, 1) - super::super::DIMMED).abs() < f64::EPSILON);
        toggle_zoom(&mut tree);
        assert!((opacity(&tree, 1) - 1.0).abs() < f64::EPSILON);
    }
}
