//! The panels around the world while playing. One layout holds them all, so that they can't overlap.

use bevy::prelude::*;
use session::{Overlay, SPEEDS, Screen};
use world::{GOAL, stage};

use crate::{
    actions::Action,
    facts::Facts,
    feed, growth, guide, inspect, link,
    pages::Page,
    style::*,
    words,
};

pub struct PlayPlugin;

impl Plugin for PlayPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(Screen::Playing), spawn);
    }
}

pub const LEFT_WIDTH: f32 = 272.0;
pub const RIGHT_WIDTH: f32 = 292.0;

fn spawn(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    commands.spawn((
        DespawnOnExit(Screen::Playing),
        Node { width: percent(100), height: percent(100), ..column(8.0) },
        Pickable::IGNORE,
    )).with_children(|root| {
        top_bar(root);
        let body = Node {
            flex_grow: 1.0,
            min_height: px(0),
            column_gap: px(10),
            padding: UiRect::new(px(8), px(8), px(0), px(8)),
            justify_content: JustifyContent::SpaceBetween,
            ..default()
        };
        root.spawn((body, Pickable::IGNORE)).with_children(|body| {
            body.spawn((Node { width: px(LEFT_WIDTH), flex_shrink: 0.0, ..column(8.0) }, Pickable::IGNORE)).with_children(|left| {
                plant_panel(left);
                growth::panel(left);
            });
            let middle = Node { flex_grow: 1.0, min_width: px(0), justify_content: JustifyContent::SpaceBetween, ..column(8.0) };
            body.spawn((middle, Pickable::IGNORE)).with_children(|middle| {
                let top = Node { align_items: AlignItems::Center, ..column(8.0) };
                middle.spawn((top, Pickable::IGNORE)).with_children(|top| {
                    danger_banner(top);
                    guide::spot(top);
                });
                middle.spawn((column(8.0), Pickable::IGNORE)).with_children(|low| {
                    feed::spot(low);
                    piece_bar(low);
                });
            });
            let right = Node { width: px(RIGHT_WIDTH), flex_shrink: 0.0, justify_content: JustifyContent::SpaceBetween, ..column(8.0) };
            body.spawn((right, Pickable::IGNORE)).with_children(|right| {
                inspect::panel(right, &mut images);
                view_panel(right);
            });
        });
    });
}

fn top_bar(root: &mut ChildSpawnerCommands) {
    let bar = Node {
        height: px(44),
        flex_shrink: 0.0,
        padding: UiRect::horizontal(px(14)),
        align_items: AlignItems::Center,
        border: UiRect::bottom(px(1)),
        ..default()
    };
    root.spawn((bar, BackgroundColor(PANEL), BorderColor::all(EDGE))).with_children(|bar| {
        // Equal outer parts keep the middle one centred.
        let part = |justify| Node { flex_basis: px(0), flex_grow: 1.0, justify_content: justify, ..row(16.0) };
        bar.spawn(part(JustifyContent::FlexStart)).with_children(|left| {
            left.spawn(row(8.0)).with_children(|time| {
                time.spawn((
                    Node { width: px(14), height: px(14), border_radius: BorderRadius::MAX, ..default() },
                    BackgroundColor(SUGAR),
                    LiveColor(|f| Color::srgb(0.55, 0.65, 0.90).mix(&SUGAR, f.daylight)),
                    Pickable::IGNORE,
                ));
                time.spawn(live_bold(|f| format!("Day {}", f.day), HEAD, TEXT));
                time.spawn((live_text(|f| format!("{:02}:00", f.hour), HEAD, MUTED), Node { min_width: px(42), ..default() }));
            });
            left.spawn(live_text(|f| words::sky(f.rain, f.daylight).into(), BODY, TEXT));
            left.spawn(row(6.0)).with_children(|wind| {
                wind.spawn(row(2.0)).with_children(|bars| {
                    let steps: [fn(&Facts) -> Color; 4] = [|f| step(f, 2.5), |f| step(f, 4.5), |f| step(f, 7.5), |f| step(f, 11.0)];
                    for (i, color) in steps.into_iter().enumerate() {
                        bars.spawn((
                            Node { width: px(3), height: px(5 + i as i32 * 3), align_self: AlignSelf::FlexEnd, ..default() },
                            BackgroundColor(RAIL), LiveColor(color), Pickable::IGNORE,
                        ));
                    }
                });
                wind.spawn((
                    live_text(|f| words::wind(f.wind).into(), BODY, TEXT),
                    LiveColor(|f| if f.wind >= 7.5 { WARN } else { TEXT }),
                ));
            });
        });
        bar.spawn((
            row(10.0),
            bevy::picking::hover::Hovered::default(),
            Tip("Your seedlings that have grown into saplings. Ten of them and you win."),
        )).with_children(|middle| {
            middle.spawn(live_bold(|f| format!("Saplings {} of {GOAL}", f.saplings), HEAD, TEXT));
            middle.spawn((row(3.0), Pickable::IGNORE)).with_children(|pips| {
                let lit: [fn(&Facts) -> Color; GOAL as usize] = [
                    |f| pip(f, 1), |f| pip(f, 2), |f| pip(f, 3), |f| pip(f, 4), |f| pip(f, 5),
                    |f| pip(f, 6), |f| pip(f, 7), |f| pip(f, 8), |f| pip(f, 9), |f| pip(f, 10),
                ];
                for color in lit {
                    pips.spawn((
                        Node { width: px(8), height: px(14), border_radius: BorderRadius::all(px(3)), ..default() },
                        BackgroundColor(RAIL), LiveColor(color), Pickable::IGNORE,
                    ));
                }
            });
        });
        bar.spawn(part(JustifyContent::FlexEnd)).with_children(|right| {
            right.spawn(row(4.0)).with_children(|speeds| {
                let mut pause = speeds.spawn((button(Action::Pause, false), ChosenIf(|f| f.paused), Tip("Pause or go on (Space)")));
                pause.with_children(|icon| {
                    for _ in 0..2 {
                        icon.spawn((
                            Node { width: px(4), height: px(13), margin: UiRect::horizontal(px(-1)), ..default() },
                            BackgroundColor(TEXT), LiveColor(|f| if f.paused { PANEL } else { TEXT }), Pickable::IGNORE,
                        ));
                    }
                });
                let chosen: [fn(&Facts) -> bool; SPEEDS.len()] =
                    [|f| running(f, 0), |f| running(f, 1), |f| running(f, 2), |f| running(f, 3), |f| running(f, 4)];
                for (i, chosen) in chosen.into_iter().enumerate() {
                    text_button(speeds, format!("{}×", SPEEDS[i]), Action::Speed(i), false)
                        .insert((ChosenIf(chosen), Tip("How fast time passes (keys 1 to 5)")));
                }
            });
            right.spawn(row(4.0)).with_children(|menu| {
                menu.spawn((button(Action::Mute, false), Tip("Turn the sound on or off (M)")))
                    .with_child(live_bold(|f| if f.muted { "Sound off" } else { "Sound on" }.into(), BODY, TEXT));
                text_button(menu, "Menu", Action::Open(Page::Pause), false).insert(Tip("Save, get help or leave (Esc)"));
            });
        });
    });
}

fn step(f: &Facts, from: f32) -> Color {
    match f.wind {
        w if w < from => RAIL,
        w if w >= 7.5 => WARN,
        _ => TEXT,
    }
}

fn pip(f: &Facts, n: u32) -> Color {
    if f.saplings >= n { LEAF } else { RAIL }
}

fn running(f: &Facts, speed: usize) -> bool {
    !f.paused && f.speed == speed
}

/// A name, a bar and optional words in one line.
fn meter(parent: &mut ChildSpawnerCommands, name: &str, color: Color, fill: fn(&Facts) -> f32) {
    parent.spawn((row(8.0), Pickable::IGNORE)).with_children(|line| {
        line.spawn((text(name, SMALL, MUTED), Node { width: px(68), ..default() }));
        bar(line, Node { flex_grow: 1.0, ..default() }, 7.0, color, fill);
    });
}

fn plant_panel(parent: &mut ChildSpawnerCommands) {
    parent.spawn(padded(column(5.0))).with_children(|panel| {
        panel.spawn((Node { justify_content: JustifyContent::SpaceBetween, ..row(8.0) }, Pickable::IGNORE)).with_children(|head| {
            head.spawn(live_bold(|f| format!("Your {}", f.kind_name.to_lowercase()), HEAD, TEXT));
            head.spawn(live_text(|f| match f.me.stage {
                stage::DEAD => "Dead".into(),
                value => format!("{}, {}", capital(words::stage_name(value)), words::health_word(f.me.health).to_lowercase()),
            }, BODY, MUTED));
        });
        meter(panel, "Health", LEAF, |f| f.me.health);
        panel.spawn((
            Node { justify_content: JustifyContent::SpaceBetween, ..row(8.0) },
            bevy::picking::hover::Hovered::default(),
            Tip("Leaves make sugar in daylight. Growth and every living part use it, so some loss at night is normal."),
        )).with_children(|line| {
            line.spawn(live_text(|f| format!("Sugar {:.1}", f.me.sugar), BODY, SUGAR));
            line.spawn((
                live_text(|f| sugar_change(f.me.income - f.me.upkeep), BODY, TEXT),
                LiveColor(|f| if f.me.income < f.me.upkeep { WARN } else { LEAF }),
            ));
        });
        panel.spawn((column(3.0), bevy::picking::hover::Hovered::default(), Tip("How well each need is met. The lowest one slows all growth.")))
            .with_children(|needs| {
                meter(needs, "Light", SUGAR, |f| f.me.light_ok);
                meter(needs, "Water", WATER, |f| f.me.water_ok);
                meter(needs, "Nitrogen", NITROGEN, |f| f.me.nitrogen_ok);
                meter(needs, "Phosphorus", PHOSPHORUS, |f| f.me.phosphorus_ok);
            });
        panel.spawn((
            live_text(|f| if f.me.stage == stage::SEED {
                "Waiting to sprout. A seed needs a day of warmth first.".into()
            } else {
                words::limiting_text(f.limiting)
            }, SMALL, TEXT),
            // Two lines always, so that the panels below don't jump.
            Node { min_height: px(30), ..default() },
        ));
        panel.spawn((
            Node { display: Display::Grid, grid_template_columns: RepeatedGridTrack::flex(2, 1.0), row_gap: px(1), column_gap: px(8), ..default() },
            Pickable::IGNORE,
        )).with_children(|sizes| {
            let lines: [fn(&Facts) -> String; 4] = [
                |f| format!("Height {}", metres(f.me.height)),
                |f| format!("Leaves {:.1} m²", f.me.leaf_area),
                |f| format!("Roots {} deep", metres(f.me.root_depth)),
                |f| format!("Roots {} wide", metres(f.me.root_spread * 2.0)),
            ];
            for line in lines { sizes.spawn(live_text(line, SMALL, MUTED)); }
        });
    });
}

fn capital(word: &str) -> String {
    let mut letters = word.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

pub fn metres(m: f32) -> String {
    if m < 1.0 { format!("{:.0} cm", m * 100.0) } else { format!("{m:.1} m") }
}

fn sugar_change(net: f32) -> String {
    if net.abs() < 0.005 { return "steady".into() }
    format!("{}{:.2} an hour", if net > 0.0 { "+" } else { "−" }, net.abs())
}

fn danger_banner(parent: &mut ChildSpawnerCommands) {
    let node = Node { max_width: px(520), ..column(2.0) };
    parent.spawn((padded(node), ShowIf(|f| f.danger.is_some()))).with_children(|banner| {
        banner.spawn((
            live_bold(|f| f.danger.as_ref().map(|d| d.title.clone()).unwrap_or_default(), HEAD, WARN),
            LiveColor(|f| if f.danger.as_ref().is_some_and(|d| d.urgent) { DANGER } else { WARN }),
        ));
        banner.spawn(live_text(|f| f.danger.as_ref().map(|d| d.advice.clone()).unwrap_or_default(), BODY, TEXT));
    });
}

/// What can be done with the picked piece, and how steering works while nothing is picked.
fn piece_bar(parent: &mut ChildSpawnerCommands) {
    let node = Node { align_self: AlignSelf::Center, justify_content: JustifyContent::Center, flex_wrap: FlexWrap::Wrap, row_gap: px(6), ..row(8.0) };
    parent.spawn((padded(node), ShowIf(|f| f.me.is_alive()))).with_children(|bar| {
        bar.spawn((
            live_text(|f| match f.picked {
                None if f.underground => "Click your plant to pick a piece. Shift + click steers roots or shoots.".into(),
                None => "Click your plant to pick a piece. Shift + click steers new shoots.".into(),
                Some(p) if f.confirm_cut => format!(
                    "This takes off {:.0}% of your {}.", p.cut.share * 100.0, if p.is_root { "roots" } else { "leaves" },
                ),
                Some(p) if p.is_root => format!("Root picked, {} from here on", words::count(p.cut.pieces, "piece", "pieces")),
                Some(p) => format!("Shoot picked, {:.1} m² of leaves from here on", p.leaf_beyond),
            }, BODY, TEXT),
            LiveColor(|f| if f.confirm_cut { WARN } else { TEXT }),
        ));
        let choices = |f: &Facts| f.picked.is_some() && !f.confirm_cut;
        bar.spawn((button(Action::Grow, false), ShowIf(choices), DisabledIf(|f| f.picked.is_none_or(|p| p.growing)),
            Tip("Wakes a bud, so that a new shoot or root starts here (G)")))
            .with_child(live_bold(|f| match f.picked {
                Some(p) if p.growing => "Already growing".into(),
                Some(p) if p.is_root => "Grow a root here".into(),
                _ => "Grow a branch here".into(),
            }, BODY, TEXT));
        text_button(bar, "Cut off", Action::Cut, false)
            .insert((ShowIf(choices), DisabledIf(|f| f.picked.is_none_or(|p| p.is_base)), Tip("Removes this piece and everything beyond it (X)")));
        text_button(bar, "Let go", Action::Unpick, false).insert(ShowIf(choices));
        text_button(bar, "Cut it off", Action::ConfirmCut, false).insert(ShowIf(|f| f.confirm_cut));
        text_button(bar, "Keep it", Action::KeepPiece, true).insert(ShowIf(|f| f.confirm_cut));
        text_button(bar, "Stop steering", Action::StopSteering, false)
            .insert((ShowIf(|f| f.me.aim != 0 && !f.confirm_cut), Tip("Lets your plant grow its own way again (C)")));
    });
}

fn view_panel(parent: &mut ChildSpawnerCommands) {
    parent.spawn(padded(column(7.0))).with_children(|panel| {
        panel.spawn((button(Action::Underground, false), ChosenIf(|f| f.underground), Tip("Cuts the ground away to show roots (Tab)")))
            .with_child(live_bold(|f| if f.underground { "Back above ground" } else { "Look underground" }.into(), BODY, TEXT));
        panel.spawn((Node { justify_content: JustifyContent::SpaceBetween, ..row(4.0) }, Pickable::IGNORE)).with_children(|line| {
            let kinds: [(&str, Overlay, fn(&Facts) -> bool); 4] = [
                ("Soil", Overlay::Soil, |f| shows(f, Overlay::Soil)),
                ("Water", Overlay::Water, |f| shows(f, Overlay::Water)),
                ("Nitrogen", Overlay::Nitrogen, |f| shows(f, Overlay::Nitrogen)),
                ("Phosphorus", Overlay::Phosphorus, |f| shows(f, Overlay::Phosphorus)),
            ];
            for (name, overlay, chosen) in kinds {
                let mut made = line.spawn((button(Action::Show(overlay), false), ChosenIf(chosen), Tip("What the soil is coloured by (O for the next one)")));
                made.entry::<Node>().and_modify(|mut node| node.padding = UiRect::axes(px(6), px(4)));
                made.with_child(bold(name, SMALL, TEXT));
            }
        });
        let legends: [(Overlay, fn(&Facts) -> bool); 4] = [
            (Overlay::Soil, |f| shows(f, Overlay::Soil)),
            (Overlay::Water, |f| shows(f, Overlay::Water)),
            (Overlay::Nitrogen, |f| shows(f, Overlay::Nitrogen)),
            (Overlay::Phosphorus, |f| shows(f, Overlay::Phosphorus)),
        ];
        for (overlay, shown) in legends {
            panel.spawn((row(8.0), ShowIf(shown), Pickable::IGNORE)).with_children(|line| legend(line, overlay));
        }
    });
}

fn shows(f: &Facts, overlay: Overlay) -> bool {
    f.underground && f.overlay == overlay
}

fn legend(line: &mut ChildSpawnerCommands, overlay: Overlay) {
    if overlay == Overlay::Soil {
        for (name, color) in link::SOIL_COLORS {
            line.spawn((
                Node { width: px(12), height: px(12), border: UiRect::all(px(1)), border_radius: BorderRadius::all(px(3)), ..default() },
                BackgroundColor(color), BorderColor::all(MUTED), Pickable::IGNORE,
            ));
            line.spawn(text(name, SMALL, MUTED));
        }
        return;
    }
    let (low, high) = if overlay == Overlay::Water { ("Dry", "Soaked") } else { ("Poor", "Rich") };
    line.spawn(text(low, SMALL, MUTED));
    let stops = link::overlay_colors(overlay).into_iter().map(ColorStop::auto).collect();
    line.spawn((
        Node { flex_grow: 1.0, height: px(9), border_radius: BorderRadius::all(px(4)), ..default() },
        BackgroundGradient::from(LinearGradient::to_right(stops)),
        Pickable::IGNORE,
    ));
    line.spawn(text(high, SMALL, MUTED));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_read_well() {
        assert_eq!(metres(0.42), "42 cm");
        assert_eq!(metres(3.21), "3.2 m");
        assert_eq!(sugar_change(0.0), "steady");
        assert_eq!(sugar_change(-0.5), "−0.50 an hour");
        assert_eq!(capital("sapling"), "Sapling");
    }
}
