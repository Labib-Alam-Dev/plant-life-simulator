//! The panel that teaches: what another plant looks like, and how the player's plant is built differently.

use bevy::prelude::*;
use session::{Game, Screen};

use crate::{
    actions::Action,
    canvas::{Canvas, side_view},
    facts::{Facts, Other},
    play::metres,
    style::*,
    words::{self, Difference},
};

/// The drawings are twice their size on a 720 pixel window, so they stay sharp on larger ones.
const PICTURE: (usize, usize) = (260, 300);
/// Differences shown at once. More would be a list and not a lesson.
const SHOWN: usize = 3;

#[derive(Resource, Default)]
struct Pictures {
    mine: Handle<Image>,
    theirs: Handle<Image>,
}

pub struct InspectPlugin;

impl Plugin for InspectPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Pictures>()
            .add_systems(Update, redraw.after(crate::facts::gather).run_if(in_state(Screen::Playing).and_then(resource_exists::<Game>)));
    }
}

pub fn panel(parent: &mut ChildSpawnerCommands, images: &mut Assets<Image>) {
    let blank = || Canvas::new(PICTURE.0, PICTURE.1).into_image();
    let pictures = Pictures { mine: images.add(blank()), theirs: images.add(blank()) };
    let shown = [pictures.mine.clone(), pictures.theirs.clone()];
    parent.commands().insert_resource(pictures);
    parent.spawn(padded(column(6.0))).with_children(|panel| {
        panel.spawn(bold("Learn from the forest", HEAD, TEXT));
        panel.spawn((
            live_text(|f| if f.teacher_alive {
                format!("Old {} trees here have found what works in this soil. Look at one, then grow like it. Click any plant to inspect it.", f.kind_name.to_lowercase())
            } else {
                format!("No mature {} is alive right now. Click any plant to inspect it.", f.kind_name.to_lowercase())
            }, SMALL, MUTED),
            ShowIf(|f| f.other.is_none()),
        ));
        panel.spawn((column(6.0), ShowIf(|f| f.other.is_some()), Pickable::IGNORE)).with_children(|about| details(about, shown));
        text_button(panel, "Find a mature tree of my kind", Action::FindTeacher, true)
            .insert((DisabledIf(|f| !f.teacher_alive), Tip("Flies to the nearest one. Press again for the next (V)")));
        panel.spawn((Node { column_gap: px(6), ..default() }, ShowIf(|f| f.other.is_some()), Pickable::IGNORE)).with_children(|line| {
            for (words, action) in [("Go to it", Action::FlyToInspected), ("My plant", Action::FlyHome), ("Close", Action::CloseInspection)] {
                let mut made = text_button(line, words, action, false);
                made.entry::<Node>().and_modify(|mut node| node.flex_grow = 1.0);
            }
        });
    });
}

fn other(f: &Facts, words: impl Fn(&Other) -> String) -> String {
    f.other.as_ref().map(words).unwrap_or_default()
}

fn details(about: &mut ChildSpawnerCommands, pictures: [Handle<Image>; 2]) {
    about.spawn(live_bold(|f| other(f, |o| {
        let info = &world::species()[o.plant.species as usize];
        format!("{}, {}", info.name, words::stage_name(o.plant.stage))
    }), 15.0, LEAF));
    about.spawn(live_text(|f| other(f, |o| {
        let children = words::count(o.plant.children, "sapling child", "sapling children");
        format!("{}. {}. {}. Has {children}.", words::health_word(o.plant.health), words::age(hours_lived(f, o)), words::generation(o.plant.generation, o.yours))
    }), SMALL, MUTED));
    about.spawn((Node { column_gap: px(8), ..default() }, Pickable::IGNORE)).with_children(|pair| {
        let labels: [fn(&Facts) -> String; 2] = [
            |f| format!("Yours, {} tall", metres(f.me.height)),
            |f| other(f, |o| format!("This one, {} tall", metres(o.plant.height))),
        ];
        for (image, label) in pictures.into_iter().zip(labels) {
            pair.spawn((column(2.0), Pickable::IGNORE)).with_children(|one| {
                one.spawn((
                    ImageNode::new(image),
                    Node { width: px(PICTURE.0 as f32 / 2.0), height: px(PICTURE.1 as f32 / 2.0), border_radius: BorderRadius::all(px(6)), ..default() },
                    BackgroundColor(Color::srgb(0.24, 0.29, 0.27)),
                    Pickable::IGNORE,
                ));
                one.spawn(live_text(label, 11.0, MUTED));
            });
        }
    });
    // Underground only the roots matter, and the soil's colour key needs the room.
    about.spawn((live_text(|f| other(f, |o| words::crown_habit(&o.shape)), SMALL, TEXT), ShowIf(|f| !f.underground)));
    about.spawn(live_text(|f| other(f, |o| words::root_habit(&o.shape)), SMALL, TEXT));
    about.spawn((column(3.0), ShowIf(|f| f.other.as_ref().is_some_and(|o| o.same_kind)), Pickable::IGNORE)).with_children(|versus| {
        versus.spawn(bold("Compared with yours", BODY, TEXT));
        let lines: [(fn(&Facts) -> String, fn(&Facts) -> bool); SHOWN] = [
            (|f| line(f, 0), |f| has_line(f, 0)),
            (|f| line(f, 1), |f| has_line(f, 1)),
            (|f| line(f, 2), |f| has_line(f, 2)),
        ];
        for (words, shown) in lines { versus.spawn((live_text(words, SMALL, WARN), ShowIf(shown))); }
    });
    about.spawn((
        live_text(|f| other(f, |_| format!("This is another kind of tree. What works for it may not work for your {}.", f.kind_name.to_lowercase())), SMALL, WARN),
        ShowIf(|f| f.other.as_ref().is_some_and(|o| !o.same_kind)),
    ));
}

fn hours_lived(f: &Facts, o: &Other) -> u32 {
    let end = if o.plant.stage == world::stage::DEAD { o.plant.died } else { f.tick };
    end.saturating_sub(o.plant.born)
}

fn differences(f: &Facts) -> Vec<Difference> {
    let mut all = f.other.as_ref().filter(|o| o.same_kind).map(|o| words::compare(&f.shape, &o.shape)).unwrap_or_default();
    if f.underground { all.retain(|d| d.aspect != words::Aspect::Height) }
    all
}

fn has_line(f: &Facts, i: usize) -> bool {
    i == 0 || differences(f).len() > i
}

fn line(f: &Facts, i: usize) -> String {
    match differences(f).get(i) {
        Some(d) => words::difference(d),
        None => "Your roots run where its roots do.".into(),
    }
}

/// Redraws the side views. Each one reads every node, so not on every frame.
fn redraw(
    time: Res<Time<Real>>,
    game: Res<Game>,
    facts: Res<Facts>,
    pictures: Res<Pictures>,
    mut images: ResMut<Assets<Image>>,
    mut last: Local<(Option<u32>, u64, f32)>,
) {
    last.2 -= time.delta_secs();
    let id = facts.other.as_ref().map(|o| o.id);
    let Some(theirs) = id else { last.0 = None; return };
    if id == last.0 && (game.revision == last.1 || last.2 > 0.0) { return }
    *last = (id, game.revision, 1.0);
    for (handle, plant) in [(&pictures.mine, game.world.env.player), (&pictures.theirs, theirs)] {
        if let Some(mut image) = images.get_mut(handle) {
            *image = side_view(&game.world, plant, PICTURE.0, PICTURE.1).into_image();
        }
    }
}
