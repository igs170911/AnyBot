//! The parts of the portal input that need no desktop: coordinates, modifiers, text and drags.

use super::*;

#[test]
fn a_point_is_scaled_from_the_screen_pixels_to_the_stream() {
    // a desktop at 200%: the picture has twice the pixels of the stream's coordinates
    assert_eq!(
        to_stream((1000, 500), (2880, 1800), Some((1440, 900))),
        (500.0, 250.0)
    );
    assert_eq!(to_stream((10, 20), (0, 0), Some((1440, 900))), (10.0, 20.0));
    assert_eq!(to_stream((10, 20), (1440, 900), None), (10.0, 20.0));
}

#[test]
fn modifiers_go_down_in_order_and_up_in_the_other() {
    assert_eq!(modifier_syms(CTRL | SHIFT), vec![0xffe1, 0xffe3]);
    assert_eq!(modifier_syms(SUPER | ALT), vec![0xffe9, 0xffeb]);
    assert!(modifier_syms(0).is_empty());
    let ops = held(
        CTRL | SHIFT,
        vec![Op::Key(0x73, true), Op::Key(0x73, false)],
    );
    assert_eq!(
        ops,
        vec![
            Op::Key(0xffe1, true),
            Op::Key(0xffe3, true),
            Op::Key(0x73, true),
            Op::Key(0x73, false),
            Op::Key(0xffe3, false),
            Op::Key(0xffe1, false),
        ]
    );
}

#[test]
fn text_is_one_keysym_press_per_character() {
    let keys: Vec<Op> = text_ops("a中\n")
        .into_iter()
        .filter(|o| !matches!(o, Op::Wait(_)))
        .collect();
    assert_eq!(
        keys,
        vec![
            Op::Key(0x61, true),
            Op::Key(0x61, false),
            Op::Key(0x0100_4e2d, true),
            Op::Key(0x0100_4e2d, false),
            Op::Key(0xff0d, true),
            Op::Key(0xff0d, false),
        ]
    );
}

#[test]
fn a_drag_holds_the_left_button_from_start_to_end() {
    let ops = drag_ops((0.0, 0.0), (80.0, 40.0));
    let moves: Vec<Op> = ops
        .iter()
        .copied()
        .filter(|o| matches!(o, Op::Move(..)))
        .collect();
    assert_eq!(moves.first(), Some(&Op::Move(0.0, 0.0)));
    assert_eq!(moves.last(), Some(&Op::Move(80.0, 40.0)));
    assert_eq!(moves.len(), 9);
    let down = ops.iter().position(|o| *o == Op::Button(BTN_LEFT, true));
    let up = ops.iter().position(|o| *o == Op::Button(BTN_LEFT, false));
    assert!(matches!((down, up), (Some(d), Some(u)) if d < u && u == ops.len() - 1));
}

#[test]
fn buttons_are_the_linux_button_codes() {
    assert_eq!(button_code(Button::Left), 0x110);
    assert_eq!(button_code(Button::Right), 0x111);
}

// FR-scr-15
#[test]
fn a_mouse_turns_by_notches_both_ways_and_a_touchpad_as_far_in_the_desktops_units() {
    let to = Op::Move(1.0, 2.0);
    let turn = |dx, dy, fine| turn_ops(to, Turn { dx, dy, fine });
    assert_eq!(
        turn(-NOTCH, 2 * NOTCH, false),
        [to, Op::Scroll(2), Op::ScrollHorizontal(-1)]
    );
    assert_eq!(turn(0, 50, true), [to, Op::Pan(0.0, 5.0)]);
}
