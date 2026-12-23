use super::*;
use crate::spans::Recorder;

fn choice(value: u64, bound: u64) -> Choice {
    Choice { value, bound }
}

/// A height, then a branch holding a flag, a key and two branches, the second with one inside it.
pub(crate) fn tree() -> Branches {
    let mut recorder = Recorder::default();
    let draw = recorder.open(Label::Draw, 0);
    let top = recorder.open(Label::Branch, 1);
    let left = recorder.open(Label::Branch, 3);
    recorder.close(left, 4);
    let field = recorder.open(Label::Field, 4);
    let right = recorder.open(Label::Branch, 4);
    let inmost = recorder.open(Label::Branch, 5);
    recorder.close(inmost, 6);
    recorder.close(right, 6);
    recorder.close(field, 6);
    recorder.close(top, 6);
    recorder.close(draw, 7);
    let choices = [(2, 3), (1, 1), (5, 9), (3, 9), (4, 9), (0, 1), (8, 9)];
    let drawn = Typed {
        spans: recorder.spans(7),
        ..Typed::bare(choices.map(|(value, bound)| choice(value, bound)).to_vec())
    };
    Branches::of(&drawn).unwrap()
}

#[test]
fn each_branch_keeps_what_it_drew_itself() {
    let tree = tree();
    let own: Vec<Vec<u64>> = (0..tree.len())
        .map(|part| tree.own(part).iter().map(|own| own.value).collect())
        .collect();
    assert_eq!(own, [vec![2, 8], vec![1, 5], vec![3], vec![4], vec![0]]);
    assert_eq!(tree.inside(TOP), [1, 2, 3, 4]);
    assert_eq!(tree.inside(3), [4]);
    assert_eq!([1, 2, 3, 4].map(|part| tree.outer(part)), [TOP, 1, 1, 3]);
    assert_eq!(tree.numbers(1), [1]);
    assert!(tree.numbers(4).is_empty());
}

#[test]
fn choices_with_no_branch_are_no_tree() {
    assert_eq!(Branches::of(&Typed::bare(vec![choice(1, 9)])), None);
}

#[test]
fn a_branch_takes_another_s_place() {
    let replaced = tree().replaced(3, 4);
    assert_eq!(replaced.inside(TOP), [1, 2, 4]);
    assert_eq!(tree().with(1, 1, 6).own(1), [choice(1, 1), choice(6, 9)]);
}

#[test]
fn a_replay_reads_each_branch_from_its_own_choices() {
    let mut replay = Replay::new(tree());
    assert_eq!(replay.next(3), 2);
    replay.opened(10);
    // The number, held to its bound, though the flag comes first; then no flag is left.
    assert_eq!([replay.next(4), replay.next(1), replay.next(9)], [4, 0, 0]);
    replay.opened(11);
    assert_eq!(replay.next(9), 3);
    replay.closed(|span| span == 11);
    replay.opened(12);
    assert_eq!(replay.next(9), 4);
    replay.closed(|span| span == 12);
    // A third branch, where the tree had two, and one inside it.
    replay.opened(13);
    replay.opened(14);
    assert_eq!(replay.next(9), 0);
    replay.closed(|span| span >= 10);
    assert_eq!([replay.next(9), replay.next(9)], [8, 0]);
}
