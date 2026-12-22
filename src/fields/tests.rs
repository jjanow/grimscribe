use super::*;

/// The same value through the typed accessors, or `None` for a field they give no access to.
fn typed(r: &Record<'_>, f: &Field) -> Option<i64> {
    let n = f.number;
    Some(match f.group {
        Group::General => match f.offset {
            0x000 => r.id().into(),
            0x022 => r.monster_experience().into(),
            0x026 => r.load().into(),
            0x028 => r.age().into(),
            0x02A => r.race().into(),
            0x02B => r.sex().into(),
            0x02C => r.class().into(),
            0x02D => r.subtype().into(),
            0x02E => r.level().into(),
            0x02F => r.times_raised().into(),
            0x030 => r.days_dead().into(),
            0x3EC => r.portrait().into(),
            0x3F7 => r.npc_number().into(),
            0x3F8 => r.spells_to_learn().into(),
            0x402 => r.old_age().into(),
            0x404 => r.experience().into(),
            0x408 => r.next_level_experience().into(),
            0x414 => r.bonus_points().into(),
            0x418 => r.martial_points().into(),
            0x41A => r.physical_points().into(),
            0x41C => r.mental_points().into(),
            _ => return None,
        },
        Group::Flags => (r.flags() >> n & 1).into(),
        Group::Conditions => {
            let c = r.condition(n)?;
            match f.part {
                "now" => c.current.into(),
                "minimum" => c.minimum.into(),
                "maximum" => c.maximum.into(),
                timer => c.timer[timer.strip_prefix("timer ")?.parse::<usize>().ok()? - 1].into(),
            }
        }
        Group::Attributes => {
            let a = r.attribute(n)?;
            match f.part {
                "base" => a.base.into(),
                "percent 1" => a.percent[0].into(),
                "percent 2" => a.percent[1].into(),
                "from items" => a.item_bonus.into(),
                _ => return None,
            }
        }
        Group::Skills => {
            let s = r.skill(n)?;
            match f.part {
                "base" => s.base.into(),
                "from items" => s.item_bonus.into(),
                "other bonus" => s.other_bonus.into(),
                "training points" => s.training.into(),
                "improved" => s.improved.into(),
                _ => s.category.into(),
            }
        }
        Group::Worn => {
            let (item, extra) = (r.worn(n)?, r.worn_extra(n)?);
            match f.part {
                "extra byte 1" => extra[0].into(),
                "extra byte 2" => extra[1].into(),
                "extra byte 4" => extra[3].into(),
                "item" => item.id.into(),
                "charges" => item.charges.into(),
                "quantity" => item.quantity.into(),
                "flags" => item.flags.into(),
                _ => extra[2].into(),
            }
        }
        Group::Spells => r.knows_spell(n)?.into(),
        Group::FormerProfessions => r.former_profession(n)?.into(),
    })
}

/// Writing each field's limits shows through the typed accessor and changes no other field or byte.
#[test]
fn every_field_agrees_with_the_typed_accessors() {
    for fill in [0x00, 0xFF, 0x5A] {
        for f in all() {
            for value in [*f.range().start(), *f.range().end()] {
                let mut bytes = [fill; RECORD_SIZE];
                let mut r = RecordMut::new(&mut bytes).unwrap();
                f.set(&mut r, value).unwrap();
                assert_eq!(f.get(&r.view()), value, "{f:?}");
                assert_eq!(typed(&r.view(), f), Some(value), "{f:?}");
                let outside = |at| !(f.offset..f.offset + f.size()).contains(&at);
                assert!(
                    (0..RECORD_SIZE).all(|at| !outside(at) || bytes[at] == fill),
                    "{f:?}"
                );
                if let Kind::Bits { shift, width } = f.kind {
                    let mask = (((1u16 << width) - 1) << shift) as u8;
                    assert_eq!(bytes[f.offset] & !mask, fill & !mask, "{f:?}");
                }
            }
        }
    }
}

#[test]
fn values_that_dont_fit_are_refused() {
    for f in all() {
        for value in [
            f.range().start() - 1,
            f.range().end() + 1,
            i64::MIN,
            i64::MAX,
        ] {
            let mut bytes = [0x5A; RECORD_SIZE];
            let mut r = RecordMut::new(&mut bytes).unwrap();
            assert_eq!(f.set(&mut r, value), Err(FieldError::TooLarge), "{f:?}");
            assert_eq!(bytes, [0x5A; RECORD_SIZE], "{f:?}");
        }
    }
}

/// No bit belongs to two fields, and what is left over is exactly what the tab shows as undecoded.
#[test]
fn fields_and_gaps_make_up_the_record() {
    let mut owned = [0u8; RECORD_SIZE];
    owned[NAME..NAME + NAME_SIZE].fill(0xFF);
    for f in all() {
        let mask = match f.kind {
            Kind::Bits { shift, width } => (((1u16 << width) - 1) << shift) as u8,
            _ => 0xFF,
        };
        for bits in &mut owned[f.offset..f.offset + f.size()] {
            assert_eq!(*bits & mask, 0, "{f:?} overlaps");
            *bits |= mask;
        }
    }
    let gaps: usize = undecoded().iter().map(|(_, length)| length).sum();
    assert_eq!(gaps, owned.iter().filter(|&&bits| bits == 0).count());
    for &(start, length) in undecoded() {
        assert!(owned[start..start + length].iter().all(|&bits| bits == 0));
    }
}
