//! A few short steps for somebody's first game, shown one at a time.

use bevy::prelude::*;
use session::{Game, Screen, View};

use crate::{actions::{Acting, Action}, facts::Facts, pages::Pages, settings::Settings, style::*};

struct Step {
    title: &'static str,
    words: &'static str,
    /// The player did what the step asks for, so it moves on by itself.
    done: fn(&Facts, &View, &Start) -> bool,
}

/// How things were when a step appeared.
#[derive(Clone, Default)]
struct Start {
    roots: u32,
}

const STEPS: [Step; 9] = [
    Step {
        title: "You are a seed",
        words: "Your seed has opened, and now it waits for you. Hold the right mouse button and drag to look around, and scroll to move closer. Then press Next.",
        done: |_, _, _| false,
    },
    Step {
        title: "Meet an old tree of your kind",
        words: "Press \"Find a mature tree of my kind\" on the right. It has already worked out how to live in this soil.",
        done: |f, _, _| f.other.as_ref().is_some_and(|o| o.same_kind && !o.yours),
    },
    Step {
        title: "Look at its roots",
        words: "Press Tab to cut the ground open through the middle of the tree. Drag with the right button to turn the cut. Do its roots dive deep, or spread out near the surface?",
        done: |_, view, _| view.underground,
    },
    Step {
        title: "Grow your first root",
        words: "Go back to your plant with F. You have one branch node and one root node. Click the root node and press Extend. A seed can't grow upwards until its roots have found water and minerals. Every point that the new root can get to lights up. Click one of them.",
        done: |f, _, start| f.me.roots > start.roots.max(1),
    },
    Step {
        title: "Look for patches",
        words: "Minerals stain the soil: pale green is nitrogen, rusty orange is phosphorus and pink is potassium. Rest the mouse on a stain to see what they hold. Your roots should head for the ones at the depth where old trees have theirs.",
        done: |f, _, _| f.ground.is_some_and(|g| g.patch.is_some()),
    },
    Step {
        title: "Open your first leaf",
        words: "The panel on the left shows what your seed still needs. Once every bar is full, click the shoot and upgrade it. That opens the first leaf, and then you can grow upwards. Don't wait too long: the seed lives on its own store.",
        done: |f, _, _| f.germination.is_none(),
    },
    Step {
        title: "Upgrade, then split",
        words: "An upgrade gives a node one more fork, so that it can split. Upgraded roots also drink faster, and upgraded branches carry more leaves.",
        done: |f, _, _| f.picked.as_ref().is_some_and(|p| p.level > 0),
    },
    Step {
        title: "Mind the seasons",
        words: "The strip at the top shows the time of year and the weather of the next three days. Oak and birch drop their leaves in autumn, so save sunlight for the winter and for new leaves in spring. Pine keeps its needles.",
        done: |_, _, _| false,
    },
    Step {
        title: "Raise a family",
        words: "An adult plant fruits and drops seeds. When ten of your seedlings are saplings, you win. Keys 1 to 6 make time pass faster.",
        done: |_, _, _| false,
    },
];

#[derive(Resource, Default)]
struct Guide {
    /// `None` when it is over.
    step: Option<usize>,
    start: Start,
}

#[derive(Component)]
struct Spot;

pub struct GuidePlugin;

impl Plugin for GuidePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Guide>()
            .add_systems(Update, (begin, advance, show).chain().after(Acting).after(crate::facts::gather)
                .run_if(in_state(Screen::Playing).and_then(resource_exists::<Game>)));
    }
}

/// Where the guide appears in the layout.
pub fn spot(parent: &mut ChildSpawnerCommands) {
    parent.spawn((Spot, Node::default(), Pickable::IGNORE));
}

fn begin(game: Res<Game>, settings: Res<Settings>, facts: Res<Facts>, mut guide: ResMut<Guide>) {
    // A loaded game is not somebody's first minute.
    if game.is_added() { *guide = Guide { step: (!settings.guide_seen && facts.day <= 1).then_some(0), start: start(&facts) } }
}

fn start(facts: &Facts) -> Start {
    Start { roots: facts.me.roots }
}

fn advance(
    mut actions: MessageReader<Action>,
    facts: Res<Facts>,
    view: Res<View>,
    pages: Res<Pages>,
    mut guide: ResMut<Guide>,
    mut settings: ResMut<Settings>,
) {
    let asked = actions.read().fold(None, |last, a| match a {
        Action::GuideNext | Action::GuideSkip => Some(*a),
        _ => last,
    });
    let Some(step) = guide.step else { return };
    if pages.is_open() { return }
    if asked != Some(Action::GuideNext) && asked != Some(Action::GuideSkip) && !(STEPS[step].done)(&facts, &view, &guide.start) { return }
    guide.start = start(&facts);
    guide.step = (asked != Some(Action::GuideSkip) && step + 1 < STEPS.len()).then_some(step + 1);
    if guide.step.is_none() { settings.guide_seen = true }
}

fn show(guide: Res<Guide>, spots: Query<Entity, With<Spot>>, added: Query<(), Added<Spot>>, mut commands: Commands) {
    if !guide.is_changed() && added.is_empty() { return }
    for spot in &spots {
        commands.entity(spot).despawn_related::<Children>();
        let Some(step) = guide.step else { continue };
        commands.entity(spot).with_children(|spot| {
            spot.spawn(edged(inset(Node { width: px(470), ..column(5.0) }), PANEL, LEAF.with_alpha(0.6))).with_children(|card| {
                card.spawn(bold(STEPS[step].title, HEAD, LEAF));
                card.spawn(text(STEPS[step].words, BODY, TEXT));
                card.spawn((Node { justify_content: JustifyContent::SpaceBetween, ..row(8.0) }, Pickable::IGNORE)).with_children(|line| {
                    line.spawn(text(format!("Step {} of {}", step + 1, STEPS.len()), SMALL, MUTED));
                    line.spawn((row(6.0), Pickable::IGNORE)).with_children(|buttons| {
                        let last = step + 1 == STEPS.len();
                        if !last { text_button(buttons, "Skip the guide", Action::GuideSkip, false); }
                        text_button(buttons, if last { "Let's grow" } else { "Next" }, Action::GuideNext, true);
                    });
                });
            });
        });
    }
}
