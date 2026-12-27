//! Clicking on plants: picking pieces of your own, inspecting others, and steering growth.

use bevy::{picking::hover::HoverMap, picking::PickingSystems, prelude::*, window::PrimaryWindow};
use session::{Game, Notice, Screen, View};
use world::{Plant, World};

use crate::{
    actions::{Acting, Action},
    link::{self, CameraFocus, PointerOnPanel, SceneCamera},
    pages::Pages,
    shape,
};

/// Cuts that take more than this share of the leaves or roots ask first.
const LARGE_CUT: f32 = 0.15;
const STEER_SHOOTS: u32 = 1;
const STEER_ROOTS: u32 = 2;

#[derive(Resource, Default)]
pub struct Picking {
    /// A large cut waits for a yes.
    pub confirm: bool,
}

pub struct PickPlugin;

impl Plugin for PickPlugin {
    fn build(&self, app: &mut App) {
        let playing = in_state(Screen::Playing).and_then(resource_exists::<Game>);
        app.init_resource::<Picking>()
            .add_systems(PreUpdate, watch_pointer.after(PickingSystems::Hover))
            .add_systems(Update, (click, act).chain().after(Acting).run_if(playing));
    }
}

fn watch_pointer(hover: Res<HoverMap>, nodes: Query<(), With<Node>>, mut on_panel: ResMut<PointerOnPanel>) {
    let over = hover.values().any(|hits| hits.keys().any(|&entity| nodes.contains(entity)));
    if on_panel.0 != over { on_panel.0 = over }
}

fn click(
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    on_panel: Res<PointerOnPanel>,
    pages: Res<Pages>,
    window: Single<&Window, With<PrimaryWindow>>,
    eye: Single<(&Camera, &GlobalTransform), With<SceneCamera>>,
    mut game: ResMut<Game>,
    mut view: ResMut<View>,
    mut picking: ResMut<Picking>,
    mut notices: MessageWriter<Notice>,
) {
    if !mouse.just_pressed(MouseButton::Left) || on_panel.0 || pages.is_open() { return }
    let (camera, transform) = *eye;
    let Some(ray) = window.cursor_position().and_then(|at| camera.viewport_to_world(transform, at).ok()) else { return };

    if keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]) {
        let steered = steer(&mut game, ray, view.underground);
        notices.write(Notice(steered.into()));
        return;
    }
    picking.confirm = false;
    let world = &game.world;
    match link::piece_at(&game, ray, view.underground) {
        Some(node) if world.nodes[node].plant == world.env.player => view.picked = Some(node),
        Some(node) => {
            view.picked = None;
            view.inspected = Some(world.nodes[node].plant);
        }
        None => view.picked = None,
    }
}

/// Points the player's shoots or roots at a clicked place, and says what happened.
fn steer(game: &mut ResMut<Game>, ray: Ray3d, underground: bool) -> &'static str {
    let world = &game.world;
    let Some(me) = world.player().filter(|p| p.is_alive()) else { return "There is nothing to steer yet" };
    let Some(at) = steer_point(game, me, ray, underground) else { return "That is too far from your plant" };
    let below = at.y < world.ground(at.x, at.z);
    let me = game.world.player_mut().expect("it was alive above");
    if below {
        me.aim |= STEER_ROOTS;
        (me.root_aim_x, me.root_aim_y, me.root_aim_z) = (at.x, at.y, at.z);
        "New roots will head for your mark"
    } else {
        me.aim |= STEER_SHOOTS;
        (me.shoot_aim_x, me.shoot_aim_y, me.shoot_aim_z) = (at.x, at.y, at.z);
        "New shoots will head for your mark"
    }
}

/// A click gives a line and not a point. Take where it passes the plant, or else where it meets the ground.
fn steer_point(game: &Game, me: &Plant, ray: Ray3d, underground: bool) -> Option<Vec3> {
    let world = &game.world;
    let base = Vec3::new(me.x, me.y, me.z);
    let reach = 6.0 + me.spread.max(me.root_spread);
    let flat = Vec3::new(ray.direction.x, 0.0, ray.direction.z);
    let land = link::ground_point(game, ray);
    // Seen from above, the upright plane through the plant is almost edge on.
    if flat.length() > 0.35 {
        let facing = flat.normalize();
        let t = (base - ray.origin).dot(facing) / ray.direction.dot(facing);
        let at = ray.get_point(t);
        let below = at.y < world.ground(at.x, at.z);
        let hidden = !underground && (below || land.is_some_and(|l| l.distance(ray.origin) < t));
        if t > 0.0 && !hidden && at.distance(base) < reach + me.height { return Some(at) }
    }
    let at = land? + Vec3::Y * 0.5;
    (at.distance(base) < reach + 4.0).then_some(at)
}

fn act(
    mut actions: MessageReader<Action>,
    mut game: ResMut<Game>,
    mut view: ResMut<View>,
    mut picking: ResMut<Picking>,
    mut camera: ResMut<CameraFocus>,
    mut notices: MessageWriter<Notice>,
) {
    for action in actions.read() {
        match *action {
            Action::Grow => match view.picked {
                None => { notices.write(Notice("Click a piece of your plant first".into())); }
                Some(node) => {
                    let said = if game.world.nodes[node].tip == 1 {
                        "It is already growing there"
                    } else if game.world.wake_bud(node) {
                        "A new shoot or root will grow there"
                    } else {
                        "Nothing can grow there"
                    };
                    notices.write(Notice(said.into()));
                }
            },
            Action::Cut => match view.picked {
                None => { notices.write(Notice("Click a piece of your plant first".into())); }
                Some(node) if shape::cut(&game.world, node).share > LARGE_CUT && !picking.confirm => picking.confirm = true,
                Some(node) => cut(&mut game, &mut view, &mut picking, node, &mut notices),
            },
            Action::ConfirmCut => if let Some(node) = view.picked { cut(&mut game, &mut view, &mut picking, node, &mut notices) },
            Action::KeepPiece => picking.confirm = false,
            Action::Unpick => {
                view.picked = None;
                picking.confirm = false;
            }
            Action::StopSteering => if let Some(me) = game.world.player_mut() && me.aim != 0 {
                me.aim = 0;
                notices.write(Notice("Your plant grows its own way again".into()));
            },
            Action::FindTeacher => {
                match next_teacher(&game.world, view.inspected) {
                    Some(id) => {
                        view.inspected = Some(id);
                        look_at(&mut camera, &game.world, id);
                    }
                    None => { notices.write(Notice("No mature tree of your kind is alive now".into())); }
                }
            }
            Action::FlyToInspected => if let Some(id) = view.inspected { look_at(&mut camera, &game.world, id) },
            Action::FlyHome => look_at(&mut camera, &game.world, game.world.env.player),
            Action::CloseInspection => view.inspected = None,
            _ => {}
        }
    }
}

fn cut(game: &mut Game, view: &mut View, picking: &mut Picking, node: usize, notices: &mut MessageWriter<Notice>) {
    picking.confirm = false;
    if game.world.prune(node) {
        view.picked = None;
        // The scene redraws plants when this changes, and the game may be paused.
        game.revision += 1;
        notices.write(Notice("Cut off".into()));
    } else {
        notices.write(Notice("The base of the plant can't be cut".into()));
    }
}

/// The closest mature tree of the player's kind, or the one after `seen` when it is one already.
fn next_teacher(world: &World, seen: Option<u32>) -> Option<u32> {
    let me = world.player()?;
    let mut found: Vec<(u32, f32)> = shape::teachers(world, me.species).map(|(id, p)| (id, (p.x - me.x).hypot(p.z - me.z))).collect();
    found.sort_by(|a, b| a.1.total_cmp(&b.1));
    let next = found.iter().position(|(id, _)| Some(*id) == seen).map_or(0, |i| (i + 1) % found.len());
    found.get(next).map(|(id, _)| *id)
}

fn look_at(camera: &mut CameraFocus, world: &World, id: u32) {
    let p = &world.plants[id as usize];
    camera.frame_plant(Vec3::new(p.x, p.y, p.z), p.height.max(p.spread * 1.5).max(0.4));
}
