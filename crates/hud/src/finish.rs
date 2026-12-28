//! The end: how the game went, why, and one thing to try next time.

use bevy::prelude::*;
use session::{Clock, Game, Screen};
use world::{DAY, GOAL, Outcome, species, stage};

use crate::{actions::Action, facts::{Facts, Story}, pages::{Page, Pages}, style::*, words};

pub struct FinishPlugin;

impl Plugin for FinishPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, open.after(crate::facts::gather).run_if(in_state(Screen::Playing).and_then(resource_exists::<Game>)));
    }
}

/// Opens the end page once, when the game is won or lost.
fn open(game: Res<Game>, mut pages: ResMut<Pages>, mut clock: ResMut<Clock>, mut before: Local<Option<Outcome>>) {
    // A loaded game that is already over shows its end again.
    if game.is_added() { *before = None }
    if game.outcome != Outcome::Playing && *before != Some(game.outcome) { pages.open(Page::End, &mut clock) }
    *before = Some(game.outcome);
}

pub fn page(parent: &mut ChildSpawnerCommands, facts: &Facts, story: &Story) {
    let won = facts.outcome == Some(Outcome::Won);
    let me = &facts.me;
    let home = species()[me.species as usize].habitat;
    let end = if me.stage == stage::DEAD { me.died } else { facts.tick };
    let days = end.saturating_sub(me.born) / DAY;
    let kind = facts.kind_name.to_lowercase();
    parent.spawn(edged(Node { width: px(660), padding: UiRect::all(px(28)), ..column(14.0) }, SOLID, EDGE)).with_children(|page| {
        let (title, story_line) = if won {
            ("Your family has taken root".to_string(), format!("{GOAL} of your seedlings are saplings now. The forest will remember your {kind}."))
        } else {
            (format!("Your {kind} has died"), words::death(me.cause).to_string())
        };
        page.spawn(bold(title, 30.0, if won { LEAF } else { DANGER }));
        page.spawn(text(story_line, HEAD, TEXT));
        page.spawn((Node { column_gap: px(12), ..default() }, Pickable::IGNORE)).with_children(|line| {
            for (value, name) in [
                (days.to_string(), if days == 1 { "day lived" } else { "days lived" }),
                (me.seeds.to_string(), if me.seeds == 1 { "seed spread" } else { "seeds spread" }),
                (format!("{} of {GOAL}", facts.saplings), "saplings"),
            ] {
                line.spawn((
                    Node { flex_basis: px(0), flex_grow: 1.0, padding: UiRect::axes(px(12), px(8)), border_radius: BorderRadius::all(px(8)), ..column(0.0) },
                    BackgroundColor(RAIL),
                )).with_children(|tile| {
                    tile.spawn(bold(value, 24.0, TEXT));
                    tile.spawn(text(name, BODY, MUTED));
                });
            }
        });
        let limit = match story.most_limiting() {
            Some(need) => format!("What held it back most: {}.", need.name().to_lowercase()),
            None => "Its needs were well met.".into(),
        };
        page.spawn(text(limit, 15.0, TEXT));
        if !won {
            page.spawn((
                Node { padding: UiRect::axes(px(14), px(10)), border: UiRect::left(px(3)), ..column(3.0) },
                BorderColor::all(LEAF),
                BackgroundColor(LEAF.with_alpha(0.10)),
            )).with_children(|hint| {
                hint.spawn(bold("What the old trees would tell you", BODY, LEAF));
                hint.spawn(text(words::lesson(&me.genes.to_array(), story.adults.as_ref(), home), 15.0, TEXT));
            });
        }
        page.spawn((Node { flex_wrap: FlexWrap::Wrap, row_gap: px(8), margin: UiRect::top(px(4)), ..row(8.0) }, Pickable::IGNORE)).with_children(|line| {
            if won {
                menu_button(line, "Keep watching", Action::KeepWatching, true);
                menu_button(line, "New game", Action::NewForest, false);
            } else {
                menu_button(line, "Try this forest again", Action::SameForest, true);
                menu_button(line, "New forest", Action::NewForest, false);
                menu_button(line, "Keep watching", Action::KeepWatching, false);
            }
            menu_button(line, "Main menu", Action::Leave, false);
        });
    });
}
