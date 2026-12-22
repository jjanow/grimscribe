use super::*;
use crate::record::RECORD_SIZE;
use crate::rules::tests::class_with_steps;

/// Steps for levels 2 to 9: 100, 200, 400 and so on.
fn class() -> Class {
    class_with_steps([100, 200, 400, 800, 1600, 3200, 6400, 12800])
}

fn at_level(level: u8, experience: u32, next: u32) -> [u8; RECORD_SIZE] {
    let mut bytes = [0; RECORD_SIZE];
    let mut r = RecordMut::new(&mut bytes).unwrap();
    r.set_level(level);
    r.set_experience(experience);
    r.set_next_level_experience(next);
    bytes
}

/// What the game does after loading, from its code: level while experience reaches the threshold.
fn play(bytes: &mut [u8; RECORD_SIZE], class: &Class) {
    let mut r = RecordMut::new(bytes).unwrap();
    while r.view().experience() >= r.view().next_level_experience() {
        let level = r.view().level() + 1;
        r.set_level(level);
        let next = r.view().next_level_experience() + class.experience_step(level) as u32;
        r.set_next_level_experience(next);
    }
}

#[test]
fn experience_gives_exactly_the_level_asked_for() {
    for from in 1..12 {
        for to in from + 1..40 {
            let mut bytes = at_level(from, 5, 300);
            let mut r = RecordMut::new(&mut bytes).unwrap();
            let needed = experience_for(&r.view(), &class(), to).unwrap();
            r.set_experience(needed - 1);
            let mut short = bytes;
            play(&mut short, &class());
            assert_eq!(Record::new(&short).unwrap().level(), to - 1);
            RecordMut::new(&mut bytes).unwrap().set_experience(needed);
            play(&mut bytes, &class());
            assert_eq!(Record::new(&bytes).unwrap().level(), to);
        }
    }
}

#[test]
fn experience_that_cant_be_given_is_refused() {
    let bytes = at_level(5, 1000, 900);
    let r = Record::new(&bytes).unwrap();
    assert_eq!(experience_for(&r, &class(), 5), Err(LevelError::NotHigher));
    assert_eq!(
        experience_for(&r, &class(), 6),
        Err(LevelError::AlreadyEnough)
    );
    let steep = class_with_steps([i32::MAX / 2; 8]);
    assert_eq!(experience_for(&r, &steep, 8), Err(LevelError::OutOfReach));
    // The game's own sum for high levels wraps to a negative step here.
    assert_eq!(experience_for(&r, &steep, 60), Err(LevelError::OutOfReach));
    assert_eq!(level_number(&r, &steep, 255), Err(LevelError::OutOfReach));
    // A threshold too low for the level can't be moved down.
    assert_eq!(level_number(&r, &class(), 1), Err(LevelError::OutOfReach));
}

#[test]
fn the_level_number_stays_put_in_the_game() {
    for (from, to) in [(5, 9), (9, 5), (5, 5), (12, 2), (2, 30)] {
        let mut bytes = at_level(from, 400_000, 400_001);
        let mut r = RecordMut::new(&mut bytes).unwrap();
        let change = level_number(&r.view(), &class(), to).unwrap();
        change.write(&mut r);
        play(&mut bytes, &class());
        let r = Record::new(&bytes).unwrap();
        assert_eq!((r.level(), r.next_level_experience()), (to, change.next));
        // Experience only goes down, and only as far as needed.
        let lowest = if to < from { change.next - 1 } else { 400_000 };
        assert_eq!(r.experience(), lowest);
    }
    // There and back again changes nothing but, perhaps, the experience.
    let bytes = at_level(5, 100, 5000);
    let r = Record::new(&bytes).unwrap();
    let mut there = bytes;
    level_number(&r, &class(), 20)
        .unwrap()
        .write(&mut RecordMut::new(&mut there).unwrap());
    let back = level_number(&Record::new(&there).unwrap(), &class(), 5).unwrap();
    assert_eq!((back.next, back.experience), (5000, 100));
}

#[test]
fn skills_are_added_forgotten_and_raised() {
    let mut bytes = [0; RECORD_SIZE];
    let mut r = RecordMut::new(&mut bytes).unwrap();
    add_skill(&mut r, 12, 2, 40).unwrap();
    add_skill(&mut r, 13, 1, 90).unwrap();
    add_skill(&mut r, 0, 2, 4).unwrap();
    r.set_skill_training(12, 9).unwrap();
    r.set_skill_improved(12, true).unwrap();
    r.set_skill_other_bonus(12, 3).unwrap();
    r.set_skill_item_bonus(12, 7).unwrap();

    assert_eq!(raise_known(&mut r, 60), 1);
    let base = |r: &RecordMut<'_>, n| r.view().skill(n).unwrap().base;
    assert_eq!([0, 12, 13, 14].map(|n| base(&r, n)), [4, 60, 90, 0]);

    forget_skill(&mut r, 12).unwrap();
    forget_skill(&mut r, 13).unwrap();
    forget_skill(&mut r, 0).unwrap();
    // All zero again, but for the bonus from items.
    assert_eq!(bytes.iter().filter(|&&b| b != 0).count(), 1);
    assert_eq!(
        Record::new(&bytes).unwrap().skill(12).unwrap().item_bonus,
        7
    );
}

#[test]
fn names_are_cleaned_as_typed() {
    assert_eq!(clean_name("Little rosy!"), "LITTLE ROSY!");
    assert_eq!(clean_name("d'Arc-2.é"), "DARC2");
    assert_eq!(clean_name(&"x".repeat(40)).len(), NAME_SIZE - 1);
}
