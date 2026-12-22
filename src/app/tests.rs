//! Drives the window by the names a screen reader would hear, without a display. Files are fixtures in a scratch folder.

use std::fs;
use std::path::PathBuf;
use std::time::SystemTime;

use eframe::egui::Key;
use eframe::egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

use super::*;
use crate::record::{MAGIC, VITALITY};
use crate::rules::tests::{game_data, game_data_with};
use crate::save::tests::fixture;
use crate::save::{PARTY_SIZE, Save};

struct Scratch {
    dir: PathBuf,
    game: GameWatch,
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

/// A sensible party: two created characters, one recruited NPC, and empty places.
fn party(gold: i32) -> Vec<u8> {
    let mut save = Save::open(fixture()).unwrap();
    save.set_gold(gold).unwrap();
    for n in 0..PARTY_SIZE {
        let mut r = save.character_mut(n).unwrap();
        for f in crate::fields::all() {
            f.set(&mut r, 0).unwrap();
        }
        let name = ["ANNA", "BRUNO", "CORA"].get(n);
        r.set_name(name.unwrap_or(&"X")).unwrap();
        if name.is_none() {
            r.put(4, [0]);
            continue;
        }
        r.set_alive(true);
        r.set_in_party(true);
        r.set_recruited(n == 2);
        r.set_race(1);
        r.set_class(2);
        r.set_sex(1);
        r.set_level(3);
        r.set_age(20);
        r.set_experience(1500);
        r.set_next_level_experience(4000);
        for a in 1..=11 {
            r.set_attribute_base(a, 50).unwrap();
        }
        r.set_attribute_item_bonus(4, 5).unwrap();
        for c in 1..=4 {
            r.set_condition_maximum(c, 100).unwrap();
            r.set_condition_current(c, 60).unwrap();
        }
        r.set_skill_category(7, 1).unwrap();
        r.set_skill_base(7, 20).unwrap();
        r.set_skill_category(9, 2).unwrap();
        r.set_skill_base(9, 80).unwrap();
    }
    save.to_bytes().unwrap()
}

struct Window {
    ui: Harness<'static, App>,
    scratch: Scratch,
}

impl Window {
    /// Slots 1 and 2 hold parties with 111 and 222 gold, slot 3 one with a wrong checksum. `names`: with the made-up
    /// game tables.
    fn new(test: &str, names: bool) -> Self {
        let dir =
            std::env::temp_dir().join(format!("grimscribe-app-{}-{test}", std::process::id()));
        let folder = dir.join("game");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("001.SVG"), party(111)).unwrap();
        fs::write(folder.join("002.SVG"), party(222)).unwrap();
        let mut damaged = party(333);
        damaged[0x52] ^= 1;
        fs::write(folder.join("003.SVG"), damaged).unwrap();

        let roots = Roots {
            config: Some(dir.join("config")),
            ..Roots::default()
        };
        paths::remember_folder(&roots, &folder).unwrap();
        let game = GameWatch::default();
        let running = game.clone();
        let state = move || {
            if running.is_running() {
                GameState::Running
            } else {
                GameState::NotRunning
            }
        };
        let env = Env {
            roots,
            backup_dir: dir.join("backups"),
            writer: SafeWriter::with(dir.join("backups"), state, SystemTime::now),
            game: game.clone(),
            check_updates: false,
        };
        let ui = Harness::builder()
            .with_size([1300.0, 1500.0])
            .build_eframe(move |cc| {
                let mut app = App::new(&cc.egui_ctx, env);
                if names {
                    app.names = game_data();
                }
                app
            });
        let mut window = Self {
            ui,
            scratch: Scratch { dir, game },
        };
        window.frames();
        window
    }

    /// The window asks to be redrawn for as long as it is open, so it never settles by itself.
    fn frames(&mut self) {
        self.ui.run_steps(4);
    }

    fn click(&mut self, name: &str) {
        self.ui.get_by_label(name).click();
        self.frames();
    }

    fn click_button(&mut self, name: &str) {
        self.ui.get_by_role_and_label(Role::Button, name).click();
        self.frames();
    }

    /// Types a number into the field of this name.
    fn number(&mut self, name: &str, value: &str) {
        self.ui
            .get_by_role_and_label(Role::SpinButton, name)
            .click();
        self.frames();
        self.ui
            .key_combination_modifiers(egui::Modifiers::COMMAND, &[Key::A]);
        self.ui.event(egui::Event::Text(value.into()));
        self.frames();
        self.ui.key_press(Key::Enter);
        self.frames();
    }

    fn sees(&self, text: &str) -> bool {
        self.ui.query_all_by_label_contains(text).next().is_some()
    }

    fn is_disabled(&self, name: &str) -> bool {
        self.ui
            .get_by_role_and_label(Role::Button, name)
            .accesskit_node()
            .is_disabled()
    }

    fn file(&self, slot: u8) -> PathBuf {
        self.scratch.dir.join("game").join(format!("{slot:03}.SVG"))
    }

    fn library(&self) -> PathBuf {
        self.scratch.dir.join("game").join("RPG100.LIB")
    }

    fn on_disk(&self, slot: u8) -> Save {
        Save::open(fs::read(self.file(slot)).unwrap()).unwrap()
    }

    fn document(&self) -> &Document {
        self.ui.state().session.as_ref().unwrap().save()
    }

    fn save(&self) -> &Save {
        self.document().as_save().unwrap()
    }
}

#[test]
fn open_edit_save_and_restore() {
    let mut w = Window::new("round", true);
    assert!(w.sees("Pick a save on the left"));
    assert!(w.sees("CORA") && w.sees("NPC"));
    w.click_button("Slot 1");
    assert!(w.is_disabled("Save changes") && w.is_disabled("Revert"));

    w.number("Gold", "5000");
    assert!(w.sees("Unsaved changes"));
    assert_eq!(w.on_disk(1).gold(), 111);
    w.click_button("Revert");
    assert_eq!(w.save().gold(), 111);
    assert!(!w.sees("Unsaved changes"));

    w.number("Gold", "5000");
    w.click_button("Save changes");
    assert!(w.sees("Saved."));
    assert_eq!(w.on_disk(1).gold(), 5000);
    assert_eq!(w.on_disk(2).gold(), 222);

    w.click_button("Backups");
    assert!(w.sees("Backups of 001.SVG"));
    w.click_button("Restore");
    assert_eq!(w.on_disk(1).gold(), 111);
    assert_eq!(w.save().gold(), 111);
}

#[test]
fn unsaved_changes_are_not_dropped_without_asking() {
    let mut w = Window::new("ask", true);
    w.click_button("Slot 1");
    w.number("Gold", "5000");
    w.click_button("Slot 2");
    assert!(w.sees("You have unsaved changes."));
    w.click_button("Keep editing");
    assert_eq!(w.save().gold(), 5000);
    w.click_button("Slot 2");
    w.click_button("Drop changes and open");
    assert_eq!(w.save().gold(), 222);
    // Without changes nobody asks.
    w.click_button("Slot 1");
    assert_eq!(w.save().gold(), 111);
}

#[test]
fn closing_the_window_asks_too() {
    let mut w = Window::new("close", true);
    w.click_button("Slot 1");
    w.number("Gold", "5000");
    let close = |w: &mut Window| {
        let input = w.ui.input_mut();
        let id = input.viewport_id;
        let info = input.viewports.entry(id).or_default();
        info.events.push(egui::ViewportEvent::Close);
        w.ui.step();
        let commands = &w.ui.output().viewport_output[&id].commands;
        let kept = commands.contains(&egui::ViewportCommand::CancelClose);
        w.ui.input_mut()
            .viewports
            .entry(id)
            .or_default()
            .events
            .clear();
        w.frames();
        kept
    };
    assert!(close(&mut w));
    assert!(w.sees("Close Grimscribe and lose them?"));
    w.click_button("Keep editing");
    w.click_button("Revert");
    assert!(!close(&mut w));
}

#[test]
fn nothing_is_saved_while_the_game_runs() {
    let mut w = Window::new("running", true);
    w.click_button("Slot 1");
    w.number("Gold", "5000");
    w.scratch.game.set(GameState::Running);
    w.frames();
    assert!(w.sees("Grimoire is running."));
    assert!(w.is_disabled("Save changes"));
    w.scratch.game.set(GameState::NotRunning);
    w.frames();
    w.click_button("Save changes");
    assert_eq!(w.on_disk(1).gold(), 5000);
}

#[test]
fn a_damaged_save_is_read_only_in_every_tab() {
    let mut w = Window::new("damaged", true);
    w.click_button("Slot 3");
    assert!(w.sees("Read only."));
    for (tab, field) in [("Stats", "Gold"), ("Skills", "Raise to")] {
        w.click_button(tab);
        let node = w.ui.get_by_role_and_label(Role::SpinButton, field);
        assert!(node.accesskit_node().is_disabled(), "{field}");
    }
    assert!(w.is_disabled("Raise") && w.is_disabled("Add skill"));
    w.click_button("Advanced");
    w.click("General (37)");
    let node = w.ui.get_by_role_and_label(Role::SpinButton, "Level");
    assert!(node.accesskit_node().is_disabled());
}

#[test]
fn stats_keep_to_the_games_limits() {
    let mut w = Window::new("stats", true);
    w.click_button("Slot 1");
    let strength = game_data().attribute_label(4);
    w.number(&strength, "250");
    w.number("Vitality maximum", "5000");
    w.number("Magic maximum", "40");
    w.number("Martial skill points", "12");
    assert!(w.sees("+5 from worn items = 105"));
    let r = w.save().character(0).unwrap();
    assert_eq!(r.attribute(4).unwrap().base, 100);
    assert_eq!(r.condition(VITALITY).unwrap().maximum, 999);
    assert_eq!(r.condition(VITALITY).unwrap().current, 60);
    assert_eq!(r.condition(MAGIC).unwrap().current, 40);
    assert_eq!(r.martial_points(), 12);
    // Only the first character was changed.
    assert_eq!(
        w.save().character(1).unwrap().attribute(4).unwrap().base,
        50
    );
}

#[test]
fn levels_by_experience_and_by_number() {
    let mut w = Window::new("levels", true);
    w.click_button("Slot 1");
    w.number("New level", "6");
    // Class 2 of the made-up tables has steps of 1000, 2000, 3000 and so on from level 2.
    w.click_button("Give experience for level 6");
    let r = w.save().character(0).unwrap();
    assert_eq!(
        (r.level(), r.experience(), r.next_level_experience()),
        (3, 11_000, 4000)
    );

    w.click("Set the level number only");
    w.click_button("Set the number to 6");
    let r = w.save().character(0).unwrap();
    assert_eq!(
        (r.level(), r.next_level_experience()),
        (6, 4000 + 3000 + 4000 + 5000)
    );
}

#[test]
fn a_name_is_typed_in_capitals_and_never_empty() {
    let mut w = Window::new("name", true);
    w.click_button("Slot 1");
    let field = |w: &mut Window, text: &str| {
        w.ui.get_by_role_and_label(Role::TextInput, "Name").click();
        w.frames();
        w.ui.key_combination_modifiers(egui::Modifiers::COMMAND, &[Key::A]);
        match text {
            "" => w.ui.key_press(Key::Delete),
            text => w.ui.event(egui::Event::Text(text.into())),
        }
        w.frames();
    };
    field(&mut w, "zoë the great");
    assert_eq!(w.save().character(0).unwrap().name(), "ZO THE GREAT");
    field(&mut w, "");
    assert!(w.sees("A character needs a name"));
    assert_eq!(w.save().character(0).unwrap().name(), "ZO THE GREAT");
}

#[test]
fn skills_are_raised_forgotten_and_added() {
    let mut w = Window::new("skills", true);
    w.click_button("Slot 1");
    w.click_button("Skills");
    w.click_button("Raise");
    let known = |w: &Window, n| {
        let s = w.save().character(0).unwrap().skill(n).unwrap();
        (s.category, s.base)
    };
    assert_eq!((known(&w, 7), known(&w, 9)), ((1, 50), (2, 80)));
    let name = game_data().skill_label(9);
    w.click_button(&format!("Forget {name}"));
    assert_eq!(known(&w, 9), (0, 0));

    // Of the made-up skills only number 49 has a category.
    w.ui.state_mut().state.new_skill = 49;
    w.frames();
    w.number("New skill base", "30");
    w.click_button("Add skill");
    assert_eq!(known(&w, 49), (3, 30));
}

#[test]
fn advanced_refuses_what_doesnt_fit() {
    let mut w = Window::new("advanced", true);
    w.click_button("Slot 1");
    w.click_button("Advanced");
    w.click("General (37)");
    w.number("Level", "300");
    assert!(w.sees("300 doesn't fit"));
    assert_eq!(w.save().character(0).unwrap().level(), 3);
    w.number("Level", "200");
    assert_eq!(w.save().character(0).unwrap().level(), 200);
}

#[test]
fn everything_works_without_the_games_tables() {
    let mut w = Window::new("numbers", false);
    w.click_button("Slot 1");
    assert!(w.sees("Changing the level needs"));
    w.number("Attribute 4", "70");
    assert_eq!(
        w.save().character(0).unwrap().attribute(4).unwrap().base,
        70
    );
    w.click_button("Skills");
    assert!(w.sees("Adding a skill needs"));
    w.number("Skill 7", "33");
    assert_eq!(w.save().character(0).unwrap().skill(7).unwrap().base, 33);
}

#[test]
fn a_slot_whose_file_is_gone_says_so() {
    let mut w = Window::new("gone", true);
    w.click_button("Slot 1");
    w.number("Gold", "5000");
    w.click_button("Save changes");
    fs::remove_file(w.file(1)).unwrap();
    w.click_button("Rescan");
    assert!(w.sees("The save is gone, but 1 of its backups"));
}

#[test]
fn settings_are_remembered() {
    let mut w = Window::new("settings", true);
    w.ui.get_by_label("Theme").click();
    w.frames();
    w.click("Light");
    let roots = &w.ui.state().env.roots;
    assert_eq!(paths::setting(roots, "theme").unwrap(), "light");
    assert!(paths::remembered_folder(roots).is_some());
}

/// The game saves into the open slot while the window is open.
#[test]
fn a_save_written_by_the_game_is_shown_again() {
    let mut w = Window::new("rewritten", true);
    w.click_button("Slot 1");
    fs::write(w.file(1), party(444)).unwrap();
    w.click_button("Rescan");
    assert_eq!(w.save().gold(), 444);
    assert!(w.sees("so it was reloaded"));
    w.number("Gold", "5000");
    w.click_button("Save changes");
    assert_eq!(w.on_disk(1).gold(), 5000);

    // With unsaved changes nothing is dropped, and nothing of the game's is overwritten.
    w.number("Gold", "6000");
    fs::write(w.file(1), party(555)).unwrap();
    w.click_button("Rescan");
    assert_eq!(w.save().gold(), 6000);
    w.click_button("Save changes");
    assert_eq!(w.on_disk(1).gold(), 555);
    assert!(w.sees("Unsaved changes"));
    w.click_button("Reload");
    w.click_button("Drop changes and open");
    assert_eq!(w.save().gold(), 555);
    assert!(!w.sees("written again, probably"));

    // Revert shows what is on the disk now, too.
    w.number("Gold", "7000");
    fs::write(w.file(1), party(666)).unwrap();
    w.click_button("Rescan");
    w.click_button("Revert");
    assert_eq!(w.save().gold(), 666);
}

/// The same without a click: the window looks every few seconds.
#[test]
fn changes_in_the_folder_are_noticed() {
    let mut w = Window::new("noticed", true);
    w.click_button("Slot 1");
    fs::write(w.file(4), party(444)).unwrap();
    fs::write(w.file(1), party(778)).unwrap();
    w.ui.state_mut().looked = Instant::now().checked_sub(Duration::from_secs(10)).unwrap();
    w.frames();
    assert!(w.sees("Slot 4"));
    assert_eq!(w.save().gold(), 778);
}

/// Class 2 of the made-up tables has books 1 and 4 and its first spells at level 4; the party is at level 3.
#[test]
fn spells_are_found_learned_and_forgotten() {
    let mut w = Window::new("spells", true);
    w.click_button("Slot 1");
    w.click_button("Spells");
    let knows = |w: &Window, id| w.save().character(0).unwrap().knows_spell(id).unwrap();
    // Spell 5 is the only one with a school, number 8, and costs 3; circles 6 and 2 for this class.
    assert!(w.sees("no circle yet, the first one comes at level 4"));
    assert!(w.sees("SKILLS 43, now 0") && w.sees("Without SKILLS 43"));
    assert!(!w.sees("SPELLS 5"));
    w.click("PAGES 8: 0 of 1 known");
    assert!(w.sees("offered from level 5") && w.sees("The character has no circle yet."));
    w.click("SPELLS 5");
    assert!(knows(&w, 5));
    assert!(w.sees("PAGES 8: 1 of 1 known"));
    assert!(!w.save().character(1).unwrap().knows_spell(5).unwrap());
    w.click("SPELLS 5");
    assert!(!knows(&w, 5));

    w.click("Only known spells");
    assert!(w.sees("No spell fits."));
    w.click("Only known spells");
    w.ui.get_by_role_and_label(Role::TextInput, "Find").click();
    w.frames();
    w.ui.event(egui::Event::Text("spells 5".into()));
    w.frames();
    assert!(w.sees("SPELLS 5") && !w.sees("Learn all of"));
    // A spell without a school isn't there, however it is called.
    w.ui.event(egui::Event::Text("0".into()));
    w.frames();
    assert!(w.sees("No spell fits."));
}

#[test]
fn all_spells_of_a_school_are_learned_up_to_the_circle() {
    let mut w = Window::new("school", true);
    w.click_button("Slot 1");
    w.click_button("Advanced");
    w.click("General (37)");
    w.number("Level", "4");
    w.click_button("Spells");
    w.click("PAGES 8: 0 of 1 known");
    assert!(w.is_disabled("Learn all of PAGES 8 up to circle 1"));
    w.click_button("Advanced");
    w.number("Level", "5");
    w.click_button("Spells");
    assert!(w.sees("level 5: up to circle 2."));
    w.click_button("Learn all of PAGES 8 up to circle 2");
    let r = w.save().character(0).unwrap();
    assert_eq!(r.knows_spell(5), Some(true));
    assert_eq!(r.knows_spell(6), Some(false));
    assert!(w.is_disabled("Learn all of PAGES 8 up to circle 2"));
}

#[test]
fn spells_say_what_stands_in_the_way() {
    let mut w = Window::new("cant", true);
    w.ui.state_mut().names = game_data_with(|tables| {
        tables.spells[5].school = 12;
        tables.spells[5].cost = 200;
    });
    w.click_button("Slot 1");
    w.click_button("Spells");
    w.click("PAGES 12: 0 of 1 known");
    assert!(w.sees("keeps this school closed"));
    assert!(w.sees("costs more than the character's full magic"));
    w.ui.get_by_role_and_label(Role::CheckBox, "Open PAGES 12 for this character")
        .click();
    w.frames();
    assert!(w.sees("SPELLS 5") && !w.sees("keeps this school closed"));

    // Nothing of a damaged save can be changed.
    w.click_button("Slot 3");
    w.click_button("Drop changes and open");
    let node = w.ui.get_by_role_and_label(Role::CheckBox, "SPELLS 5");
    assert!(node.accesskit_node().is_disabled());
}

#[test]
fn spells_without_the_games_tables_say_why() {
    let mut w = Window::new("nospells", false);
    w.click_button("Slot 1");
    w.click_button("Spells");
    assert!(w.sees("The character knows 0 spells."));
    assert!(w.sees("Grimoire.exe is not in this folder"));
}

/// A party with a poisoned and cursed first character, a dead second and a well third.
fn hurt_party() -> Vec<u8> {
    let mut save = Save::open(party(111)).unwrap();
    for n in 0..3 {
        let mut r = save.character_mut(n).unwrap();
        for c in 1..=4 {
            r.set_condition_current(c, 100).unwrap();
        }
        for c in 5..=30 {
            r.set_condition_maximum(c, 100).unwrap();
        }
    }
    let mut r = save.character_mut(0).unwrap();
    r.set_condition_current(MAGIC, 40).unwrap();
    r.set_condition_current(VITALITY, 60).unwrap();
    for c in [16, 17, 19, 25] {
        r.set_condition_current(c, 30).unwrap();
    }
    let mut r = save.character_mut(1).unwrap();
    r.set_alive(false);
    r.set_days_dead(7);
    r.set_condition_current(crate::record::HITPOINTS, -18)
        .unwrap();
    save.to_bytes().unwrap()
}

fn hurt_window(test: &str, names: bool) -> Window {
    let mut w = Window::new(test, names);
    fs::write(w.file(1), hurt_party()).unwrap();
    w.click_button("Rescan");
    w.click_button("Slot 1");
    w.click_button("Health");
    w
}

#[test]
fn one_character_is_healed_step_by_step() {
    let mut w = hurt_window("heal", true);
    let current = |w: &Window, who: usize, c: usize| {
        let r = w.save().character(who).unwrap();
        r.condition(c).unwrap().current
    };
    assert!(w.is_disabled("Fill hitpoints") && !w.sees("Revive the character first"));
    w.click_button("Fill magic");
    assert_eq!(current(&w, 0, MAGIC), 100);
    assert_eq!(current(&w, 0, VITALITY), 60);
    w.click_button("Fill all bars");
    assert_eq!(current(&w, 0, VITALITY), 100);
    assert!(w.is_disabled("Fill all bars"));

    assert!(w.sees("or it can bring this back"));
    w.click_button("Clear CONDITIONS 16");
    assert!(!w.sees("or it can bring this back"));
    assert_eq!([16, 17, 19].map(|c| current(&w, 0, c)), [0, 30, 30]);
    w.click_button("Clear all ailments");
    assert!(w.sees("None."));
    assert_eq!([16, 17, 19, 25].map(|c| current(&w, 0, c)), [0, 0, 0, 30]);
    assert!(w.sees("CONDITIONS 25"));

    // Nobody else was touched.
    assert!(!w.save().character(1).unwrap().is_alive());
}

#[test]
fn the_dead_are_revived() {
    let mut w = hurt_window("revive", false);
    w.ui.state_mut().choose(1);
    w.frames();
    assert!(w.sees("Dead for 7 days") && w.sees("Revive the character first"));
    assert!(w.is_disabled("Fill hitpoints"));
    w.click_button("Revive");
    let r = w.save().character(1).unwrap();
    assert!(r.is_alive());
    assert_eq!((r.days_dead(), r.times_raised()), (0, 0));
    assert_eq!(r.attribute(5).unwrap().base, 50);
    assert_eq!(r.condition(crate::record::HITPOINTS).unwrap().current, 100);
    assert!(!w.sees("Dead for"));
}

#[test]
fn everybody_is_healed_at_once() {
    let mut w = hurt_window("everybody", true);
    w.click_button("Heal everybody");
    for n in 0..PARTY_SIZE {
        let r = w.save().character(n).unwrap();
        assert!(r.is_empty() || r.is_alive() && !crate::heal::needs_healing(&r));
        assert_eq!(r.is_empty(), n > 2);
    }
    assert!(w.is_disabled("Heal everybody") && w.sees("Everyone is well"));
    w.click_button("Save changes");
    assert!(w.on_disk(1).character(1).unwrap().is_alive());
}

#[test]
fn crafts_and_former_professions_are_ticked() {
    let mut w = Window::new("crafts", true);
    w.click_button("Slot 1");
    w.click_button("Profession");
    let names = game_data();
    w.click(&names.craft_label(5));
    w.click(&format!("Held before: {}", names.class_label(9)));
    let r = w.save().character(0).unwrap();
    assert_eq!(r.flags() >> 24, 1 << 4);
    let held: Vec<usize> = (1..=16)
        .filter(|&n| r.former_profession(n).unwrap())
        .collect();
    assert_eq!(held, [9]);
    w.click(&names.craft_label(5));
    assert_eq!(w.save().character(0).unwrap().flags() >> 24, 0);
}

/// Picks an entry of the profession list.
fn pick_profession(w: &mut Window, class: usize) {
    w.ui.get_by_role_and_label(Role::ComboBox, "New profession")
        .click();
    w.frames();
    w.click_button(&game_data().class_label(class));
}

#[test]
fn a_profession_is_changed_as_the_game_does_it() {
    let mut w = Window::new("profession", true);
    w.click_button("Slot 1");
    w.click_button("Profession");
    let names = game_data();
    assert!(!w.sees("What changes"));
    pick_profession(&mut w, 1);
    // Shown first, and nothing done yet.
    assert!(w.sees("What changes"));
    assert!(w.sees("Experience for the next level") && w.sees("known, at 0"));
    assert!(!w.sees("Unsaved changes"));
    w.click_button(&format!("Change to {}", names.class_label(1)));
    let r = w.save().character(0).unwrap();
    assert_eq!((r.class(), r.level()), (1, 1));
    assert_eq!((r.experience(), r.next_level_experience()), (1500, 4500));
    let base = |n| r.attribute(n).unwrap().base;
    assert_eq!((base(1), base(4), base(11)), (40, 45, 50));
    assert_eq!(r.former_profession(2), Some(true));
    // Class 1 of the made-up tables changes to nothing.
    assert!(w.sees("There is no profession the character can change to"));
}

#[test]
fn a_profession_is_just_changed() {
    let mut w = Window::new("keep", true);
    w.click_button("Slot 1");
    w.click_button("Profession");
    w.click("Just change it");
    pick_profession(&mut w, 1);
    w.click_button(&format!("Change to {}", game_data().class_label(1)));
    let r = w.save().character(0).unwrap();
    assert_eq!((r.class(), r.level()), (1, 3));
    assert_eq!((r.experience(), r.next_level_experience()), (1500, 2000));
    assert_eq!(r.attribute(1).unwrap().base, 50);
    assert_eq!(r.former_profession(2), Some(false));
}

#[test]
fn a_threshold_that_cant_be_converted_is_explained() {
    let mut w = Window::new("threshold", true);
    w.click_button("Slot 1");
    w.click_button("Advanced");
    w.click("General (37)");
    w.number("Experience for the next level", "10");
    w.click_button("Profession");
    w.click("Just change it");
    assert!(w.sees("can't be converted to other steps"));
    assert!(w.sees("There is no profession the character can change to"));
}

#[test]
fn a_profession_out_of_reach_says_why() {
    let mut w = Window::new("reach", true);
    w.click_button("Slot 1");
    let strength = game_data().attribute_label(4);
    w.number(&strength, "44");
    w.click_button("Profession");
    assert!(w.sees(&format!("{strength} 45 (has 44)")));
    // The recruited one.
    w.ui.state_mut().choose(2);
    w.frames();
    assert!(w.sees("Not offered for a recruited character"));
}

#[test]
fn a_profession_needs_the_games_tables() {
    let mut w = Window::new("no-tables", false);
    w.click_button("Slot 1");
    w.click_button("Profession");
    assert!(w.sees("Changing the profession needs"));
    w.click("Craft 1");
    assert_eq!(w.save().character(0).unwrap().craft(0), Some(true));
}

#[test]
fn a_damaged_saves_professions_are_only_shown() {
    let mut w = Window::new("damaged-profession", true);
    w.click_button("Slot 3");
    w.click_button("Profession");
    let label = game_data().craft_label(1);
    let node = w.ui.get_by_role_and_label(Role::CheckBox, &label);
    assert!(node.accesskit_node().is_disabled());
    let node = w.ui.get_by_role_and_label(Role::ComboBox, "New profession");
    assert!(node.accesskit_node().is_disabled());
}

/// Slot 1 with the armoury's sword, shield and an unidentified quest key among the party's items, and a Library.
fn armed_window(test: &str) -> Window {
    let mut w = Window::new(test, true);
    let mut save = Save::open(party(111)).unwrap();
    for n in 0..crate::save::PARTY_ITEMS {
        save.set_party_item(n, Default::default()).unwrap();
    }
    for (n, id, flags) in [(0, 20, 1 << 25), (1, 22, 1 << 25), (4, 24, 1 << 24)] {
        let item = crate::record::Item {
            id,
            charges: 2,
            quantity: 1,
            flags,
        };
        save.set_party_item(n, item).unwrap();
    }
    for n in 0..3 {
        let mut r = save.character_mut(n).unwrap();
        for place in 0..=10 {
            r.set_worn(place, Default::default()).unwrap();
        }
    }
    save.character_mut(1).unwrap().set_class(1);
    // No kind of item is needed by a quest, but for the mark on the copy above.
    let mut bytes = save.to_bytes().unwrap();
    bytes[0x4063 + 0x8BE2..][..128].fill(0);
    crate::save::tests::fix_up(&mut bytes);
    fs::write(w.file(1), bytes).unwrap();
    fs::write(
        w.library(),
        crate::library::tests::library(&["LENA", "LARS"]),
    )
    .unwrap();
    w.ui.state_mut().names = crate::gear::tests::armoury();
    w.click_button("Rescan");
    w.click_button("Slot 1");
    w
}

fn type_into(w: &mut Window, field: &str, text: &str) {
    w.ui.get_by_role_and_label(Role::TextInput, field).click();
    w.frames();
    w.ui.event(egui::Event::Text(text.into()));
    w.frames();
}

#[test]
fn items_are_put_on_and_taken_off() {
    let mut w = armed_window("equipment");
    w.click_button("Equipment");
    let names = crate::gear::tests::armoury();
    let prime = names.place_label(6);
    w.click_button(&format!("Choose for {prime}"));
    w.click_button("Put on Sword from slot 1");
    let r = w.save().character(0).unwrap();
    assert_eq!((r.worn(6).unwrap().id, r.item_to_hit()), (20, 5));
    assert!(w.save().party_item(0).unwrap().is_empty());
    w.click_button("Put on new Greatsword");
    assert_eq!(w.save().character(0).unwrap().worn(6).unwrap().id, 21);
    assert_eq!(w.save().party_item(0).unwrap().id, 20);
    w.click_button(&format!("Take off {prime}"));
    assert!(w.save().character(0).unwrap().worn(6).unwrap().is_empty());
    assert!(w.is_disabled(&format!("Take off {prime}")));

    // The second character's class may wear none of it.
    w.ui.state_mut().choose(1);
    w.frames();
    w.click_button(&format!("Choose for {prime}"));
    assert!(w.is_disabled("Put on Sword from slot 1"));
    assert!(w.sees("can't wear it: profession") && w.sees("nothing that fits"));
}

#[test]
fn the_partys_items_are_changed() {
    let mut w = armed_window("inventory");
    w.click_button("Inventory");
    assert!(w.sees("3 of 100 slots used") && w.sees("ANNA, CORA"));
    // The quest item is locked.
    assert!(w.is_disabled("Remove slot 5") && !w.is_disabled("Remove slot 1"));
    w.click_button("Identify slot 5");
    assert!(w.save().party_item(4).unwrap().is_identified());
    assert!(w.is_disabled("Identify all"));
    w.click("Unlock quest items");
    w.number("Charges in slot 5", "99");
    assert_eq!(w.save().party_item(4).unwrap().charges, 12);
    w.click_button("Remove slot 5");
    w.click_button("Remove slot 1");
    assert!(w.save().party_item(4).unwrap().is_empty());

    type_into(&mut w, "Find a new one", "shie");
    w.click_button("Add Shield");
    assert_eq!(w.save().party_item(0).unwrap().id, 22);
    w.click_button("Save changes");
    assert_eq!(w.on_disk(1).party_item(0).unwrap().id, 22);
    assert!(w.sees("In bags"));
}

#[test]
fn race_sex_and_portrait_are_changed() {
    let mut w = armed_window("looks");
    w.click_button("Appearance");
    w.click("Female");
    assert_eq!(w.save().character(0).unwrap().sex(), 2);
    let race = game_data().race_label(14);
    w.ui.state_mut().state.looks.choose_race(14);
    w.frames();
    assert!(w.sees("Natural armour") && w.save().character(0).unwrap().race() == 1);
    w.click_button(&format!("Change to {race}"));
    let r = w.save().character(0).unwrap();
    assert_eq!((r.race(), r.natural_armour(), r.power()), (14, 22, 5));
    // The recruited one keeps what the story gave.
    w.ui.state_mut().choose(2);
    w.frames();
    assert!(w.sees("can't be changed here") && !w.sees("Choose a race"));
}

#[test]
fn a_portrait_is_picked_from_the_games_pictures() {
    let mut w = armed_window("portrait");
    w.ui.state_mut().names = crate::rules::tests::with_portraits(crate::gear::tests::armoury());
    w.click_button("Appearance");
    assert!(w.sees("Portrait number 0"));
    w.click_button("Portrait 7");
    assert_eq!(w.save().character(0).unwrap().portrait(), 7);
}

#[test]
fn library_characters_are_edited_and_copied_both_ways() {
    let mut w = armed_window("library");
    w.click_button("Library");
    assert!(w.document().is_library() && !w.sees("Gold, shared"));
    assert!(
        w.ui.query_by_role_and_label(Role::Button, "Inventory")
            .is_none()
    );
    let strength = game_data().attribute_label(4);
    w.number(&strength, "77");
    w.click_button("Copy character");
    w.click_button("Save changes");
    let bytes = fs::read(w.library()).unwrap();
    let on_disk = crate::library::Library::open(bytes).unwrap();
    assert_eq!(on_disk.problem(), None);
    assert_eq!(on_disk.character(0).unwrap().attribute(4).unwrap().base, 77);

    w.click_button("Slot 1");
    w.click_button("Add LENA here");
    let r = w.save().character(3).unwrap();
    assert_eq!(
        (r.name().as_str(), r.attribute(4).unwrap().base),
        ("LENA", 77)
    );
    assert_eq!(w.ui.state().who, 3);

    // ANNA goes the other way, over LARS.
    w.ui.state_mut().choose(0);
    w.frames();
    w.click_button("Copy character");
    w.click_button("Save changes");
    w.click_button("Library");
    w.ui.state_mut().choose(1);
    w.frames();
    w.click_button("Replace LARS with ANNA");
    let r = w.document().character(1).unwrap();
    assert_eq!(
        (r.name().as_str(), r.id(), r.library_number()),
        ("ANNA", 0, 2)
    );
    assert_eq!(w.document().places(), 2);

    // Healing goes for everyone there.
    w.click_button("Health");
    assert!(w.sees("The whole Library"));
}

/// The smallest size the window can have.
#[test]
fn every_tab_is_in_reach_in_a_small_window() {
    let mut w = armed_window("small");
    w.ui.set_size([900.0, 560.0].into());
    w.frames();
    for tab in ["Stats", "Equipment", "Inventory", "Appearance", "Advanced"] {
        let right = w.ui.get_by_label(tab).rect().right();
        assert!(right <= 900.0, "{tab} ends at {right}");
    }
    // Nor do long texts push the buttons of a row out.
    let prime = crate::gear::tests::armoury().place_label(6);
    for (tab, button) in [
        ("Equipment", format!("Take off {prime}")),
        ("Inventory", "Remove slot 1".into()),
    ] {
        w.click_button(tab);
        let right = w.ui.get_by_label(&button).rect().right();
        assert!(right <= 900.0, "{button} ends at {right}");
    }
}

#[test]
fn a_damaged_library_is_read_only_and_recruits_cant_be_copied() {
    let mut w = armed_window("bad-library");
    w.ui.state_mut().choose(2);
    w.frames();
    assert!(w.is_disabled("Copy character"));
    let mut bytes = fs::read(w.library()).unwrap();
    bytes[0x20] ^= 1;
    fs::write(w.library(), bytes).unwrap();
    w.click_button("Rescan");
    w.click_button("Library");
    assert!(w.sees("the game won't open it"));
    w.click_button("Equipment");
    let place = game_data().place_label(6);
    assert!(w.is_disabled(&format!("Choose for {place}")));
}
