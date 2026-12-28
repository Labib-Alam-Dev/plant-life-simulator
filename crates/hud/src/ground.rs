//! The box beside the pointer that says what a point of the ground holds, and the patch it belongs to.

use bevy::{prelude::*, window::PrimaryWindow};
use session::Screen;
use world::Amounts;

use crate::{facts::{Facts, Ground}, growth::dot, play::metres, style::*, words::{self, CURRENCIES, amount}};

#[derive(Component)]
struct GroundBox;

pub struct GroundPlugin;

impl Plugin for GroundPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(Screen::Playing), spawn)
            .add_systems(Update, follow.after(live).run_if(in_state(Screen::Playing)));
    }
}

fn ground(f: &Facts, words: impl Fn(&Ground) -> String) -> String {
    f.ground.as_ref().map(words).unwrap_or_default()
}

fn spawn(mut commands: Commands) {
    let node = Node { position_type: PositionType::Absolute, width: px(216), ..column(3.0) };
    commands.spawn((edged(inset(node), SOLID, EDGE), GroundBox, DespawnOnExit(Screen::Playing), GlobalZIndex(90), Pickable::IGNORE,
        ShowIf(|f| f.ground.is_some()))).with_children(|panel| {
        panel.spawn((live_bold(|f| ground(f, |g| words::ground_title(g.kind, g.patch.is_some())), HEAD, TEXT),
            LiveColor(|f| f.ground.as_ref().map_or(TEXT, |g| words::ground_color(g.kind)))));
        panel.spawn(live_text(|f| ground(f, |g| match &g.patch {
            Some(p) => format!("{} wide, {} below ground", metres(p.wide * 2.0), metres(g.depth)),
            None => format!("{} below ground", metres(g.depth)),
        }), SMALL, MUTED));
        panel.spawn(live_text(|f| ground(f, |g| words::ground_note(g.kind).into()), SMALL, MUTED));
        panel.spawn((live_bold(|f| ground(f, |g| if g.patch.is_some() { "The whole patch holds" } else { "This point holds" }.into()), SMALL, TEXT), Node { margin: UiRect::top(px(3)), ..default() }));
        let lines: [fn(&Facts) -> String; 4] = [|f| held(f, 2), |f| held(f, 3), |f| held(f, 4), |f| held(f, 5)];
        for (i, line) in lines.into_iter().enumerate() {
            let currency = &CURRENCIES[i + 2];
            panel.spawn((Node { justify_content: JustifyContent::SpaceBetween, ..row(6.0) }, Pickable::IGNORE)).with_children(|one| {
                one.spawn((row(6.0), Pickable::IGNORE)).with_children(|name| {
                    name.spawn(dot(currency.color));
                    name.spawn(text(currency.name, SMALL, TEXT));
                });
                one.spawn(live_bold(line, BODY, currency.color));
            });
        }
    });
}

fn held(f: &Facts, k: usize) -> String {
    ground(f, |g| {
        let sum: &Amounts = g.patch.as_ref().map_or(&g.point, |p| &p.holds);
        amount(k, sum.to_array()[k])
    })
}

/// Stays beside the pointer and inside the window.
fn follow(scale: Res<UiScale>, window: Single<&Window, With<PrimaryWindow>>, mut place: Single<(&mut Node, &ComputedNode), With<GroundBox>>) {
    let Some(pointer) = window.cursor_position() else { return };
    let pointer = pointer / scale.0;
    let (node, computed) = &mut *place;
    let size = computed.size() * computed.inverse_scale_factor();
    let room = window.size() / scale.0 - size - 8.0;
    node.left = px((pointer.x + 18.0).min(room.x).max(8.0));
    node.top = px((pointer.y + 18.0).min(room.y).max(52.0));
}
