//! Every description the player reads that depends on what is happening. All of it is plain functions, with tests.

use bevy::color::Color;
use world::{DAY, Env, Habitat, Refusal, SEASON, cause, soil, stage};

use crate::{shape::Shape, style::{CARBON, NITROGEN, PHOSPHORUS, POTASSIUM, SUGAR, TEXT, WATER}};

/// Something a plant earns and spends, in the order of `world::Amounts::to_array`.
pub struct Currency {
    pub name: &'static str,
    pub short: &'static str,
    pub color: Color,
    /// Shown for each unit of the world, to avoid small fractions.
    scale: f32,
}

pub const CURRENCIES: [Currency; 6] = [
    Currency { name: "Sunlight", short: "sun", color: SUGAR, scale: 10.0 },
    Currency { name: "Carbon dioxide", short: "CO₂", color: CARBON, scale: 10.0 },
    Currency { name: "Water", short: "water", color: WATER, scale: 100.0 },
    Currency { name: "Nitrogen", short: "N", color: NITROGEN, scale: 100.0 },
    Currency { name: "Phosphorus", short: "P", color: PHOSPHORUS, scale: 100.0 },
    Currency { name: "Potassium", short: "K", color: POTASSIUM, scale: 100.0 },
];

/// An amount of a currency as the player reads it.
pub fn amount(currency: usize, value: f32) -> String {
    match value * CURRENCIES[currency].scale {
        v if v >= 10_000.0 => format!("{:.0}k", v / 1000.0),
        v if v >= 1000.0 => format!("{:.1}k", v / 1000.0),
        v if v > 0.0 && v < 1.0 => "<1".into(),
        v => format!("{v:.0}"),
    }
}

pub fn node_title(is_root: bool, level: u32) -> String {
    format!("{} node, level {level}", if is_root { "Root" } else { "Branch" })
}

pub fn node_line(forks: u32, level: u32, is_root: bool) -> String {
    let what = if is_root { "root" } else { "branch" };
    match forks {
        0 if level >= world::MOST_LEVEL => "Every fork is taken, and it can't be upgraded further.".into(),
        0 => format!("Every fork is taken. An upgrade makes room for one more {what}."),
        1 => format!("One {what} can start here. Upgrade it first to split it."),
        n => format!("Splits into {n}."),
    }
}

/// What to do while choosing points for new growth.
pub fn aim_line(split: bool, chosen: usize, most: usize) -> String {
    match (split, chosen) {
        (false, _) => "Click a glowing point to grow there.".into(),
        (true, 0) => format!("Click up to {most} glowing points, one for each new end."),
        _ => format!("{chosen} of {most} chosen. Click another, or grow now."),
    }
}

/// Why a move can't be made.
pub fn refusal(why: Refusal, is_root: bool) -> String {
    match why {
        Refusal::NotYours => "Only nodes of your own living plant can grow".into(),
        Refusal::Growing => "It is still growing".into(),
        Refusal::Full => "No free fork. Upgrade it first".into(),
        Refusal::Blocked if is_root => "Rock or the surface is in the way".into(),
        Refusal::Blocked => "The ground or a boulder is in the way".into(),
        Refusal::MostLevel => "As good as it gets".into(),
        Refusal::TooPoor(k) => format!("Not enough {} yet", CURRENCIES[k].name.to_lowercase()),
        Refusal::WorldFull => "The forest is too full for more".into(),
        Refusal::NoGround => "Its roots must find enough water and minerals first".into(),
        Refusal::NoLeaf => "Upgrade it to open the first leaf before it can grow".into(),
    }
}

/// What a material of the grid is called.
pub fn ground_title(kind: u8, patch: bool) -> String {
    match kind {
        soil::NITRATE => "Nitrogen patch",
        soil::PHOSPHATE => "Phosphorus patch",
        soil::POTASH => "Potassium patch",
        soil::WATER if patch => "Spring",
        soil::WATER => "Water",
        soil::SAND => "Sand",
        soil::PEAT => "Peat",
        soil::ROCK => "Rock",
        soil::CLAY => "Clay",
        soil::GRAVEL => "Gravel",
        soil::AIR => "Air",
        _ => "Loam",
    }.into()
}

pub fn ground_color(kind: u8) -> Color {
    match kind {
        soil::NITRATE => NITROGEN,
        soil::PHOSPHATE => PHOSPHORUS,
        soil::POTASH => POTASSIUM,
        soil::WATER => WATER,
        _ => TEXT,
    }
}

pub fn ground_note(kind: u8) -> &'static str {
    match kind {
        soil::NITRATE | soil::PHOSPHATE | soil::POTASH => "Send a root in and upgrade it there.",
        soil::WATER => "It fills up again by itself.",
        soil::SAND => "Water runs straight through it.",
        soil::PEAT => "Always wet, and short of air.",
        soil::ROCK => "No root gets through.",
        soil::CLAY => "Holds water for a long time.",
        soil::GRAVEL => "Dries out fast and holds little food.",
        soil::AIR => "",
        _ => "Holds some water and a little food.",
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Need {
    Light,
    Water,
    Nitrogen,
    Phosphorus,
    Potassium,
}

pub const NEEDS: [Need; 5] = [Need::Light, Need::Water, Need::Nitrogen, Need::Phosphorus, Need::Potassium];

impl Need {
    pub fn name(self) -> &'static str {
        match self {
            Need::Light => "Light",
            Need::Water => "Water",
            Need::Nitrogen => "Nitrogen",
            Need::Phosphorus => "Phosphorus",
            Need::Potassium => "Potassium",
        }
    }

    fn remedy(self) -> &'static str {
        match self {
            Need::Light => "It needs leaves in brighter places.",
            Need::Water => "It needs roots in wet soil or a spring.",
            Need::Nitrogen => "Send a root into a pale green patch.",
            Need::Phosphorus => "Send a root into a rusty orange patch.",
            Need::Potassium => "Send a root into a pink patch.",
        }
    }
}

/// The need that holds the plant back most, or none when all are well met. `met` is in the order of `NEEDS`.
pub fn limiting(met: [f32; 5]) -> Option<Need> {
    let (i, &lowest) = met.iter().enumerate().min_by(|a, b| a.1.total_cmp(b.1))?;
    (lowest < 0.85).then_some(NEEDS[i])
}

pub const ASLEEP: &str = "It sleeps through the cold, and lives on saved sunlight until its new leaves open.";

pub fn limiting_text(need: Option<Need>) -> String {
    match need {
        None => "All its needs are met.".into(),
        Some(need) => format!("Held back most by {}. {}", need.name().to_lowercase(), need.remedy()),
    }
}

pub fn stage_name(value: u32) -> &'static str {
    match value {
        stage::SEED => "seed",
        stage::SEEDLING => "seedling",
        stage::SAPLING => "sapling",
        stage::ADULT => "adult",
        stage::DEAD => "dead",
        _ => "gone",
    }
}

pub fn health_word(health: f32) -> &'static str {
    match health {
        h if h > 0.9 => "Healthy",
        h if h > 0.6 => "Weakened",
        h if h > 0.3 => "Struggling",
        h if h > 0.0 => "Dying",
        _ => "Dead",
    }
}

pub fn age(hours: u32) -> String {
    match hours / world::DAY {
        0 => "Under a day old".into(),
        1 => "1 day old".into(),
        days => format!("{days} days old"),
    }
}

pub fn count(n: u32, one: &str, many: &str) -> String {
    match n {
        0 => format!("no {many}"),
        1 => format!("1 {one}"),
        n => format!("{n} {many}"),
    }
}

/// What `generation` means for a plant that isn't the player's.
pub fn generation(n: u32, yours: bool) -> String {
    match (n, yours) {
        (1, true) => "Your child".into(),
        (2, true) => "Your grandchild".into(),
        (_, true) => "Your descendant".into(),
        (0, _) => "One of the first trees here".into(),
        (n, _) => format!("{} generation born here", ordinal(n)),
    }
}

fn ordinal(n: u32) -> String {
    let end = match (n % 10, n % 100) {
        (1, t) if t != 11 => "st",
        (2, t) if t != 12 => "nd",
        (3, t) if t != 13 => "rd",
        _ => "th",
    };
    format!("{n}{end}")
}

/// Where the roots go, and how many there are.
pub fn root_habit(shape: &Shape) -> String {
    if !shape.roots_formed { return "Roots: too young to show a pattern yet.".into() }
    let way = match shape.root_slope {
        s if s > 0.9 => "Roots reach deep down",
        s if s > 0.45 => "Roots go down and outwards about equally",
        _ => "Roots spread wide, close to the surface",
    };
    let share = match shape.root_share {
        s if s > 8.5 => "with a lot of root for its leaves",
        s if s > 2.4 => "with roots and leaves in balance",
        _ => "with little root for its leaves",
    };
    format!("{way}, {share}.")
}

pub fn crown_habit(shape: &Shape) -> String {
    if !shape.crown_formed { return "Crown: too young to show a pattern yet.".into() }
    let form = match shape.crown_slope {
        s if s > 5.0 => "Crown is tall and narrow",
        s if s > 2.8 => "Crown is taller than it is wide",
        _ => "Crown is broad and spreading",
    };
    let cover = if shape.bareness > 5.5 { "with a lot of bare wood" } else { "and full of leaves" };
    format!("{form}, {cover}.")
}

/// One way in which two plants are built differently.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Aspect {
    Depth,
    Reach,
    Height,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Difference {
    pub aspect: Aspect,
    pub yours: f32,
    pub theirs: f32,
}

impl Difference {
    /// How many times larger one is than the other, as a logarithm.
    fn size(&self) -> f32 {
        ((self.theirs + 0.1) / (self.yours + 0.1)).ln().abs()
    }
}

/// Compares two plants. Where the roots lie comes first, because that decides who lives.
pub fn compare(you: &Shape, them: &Shape) -> Vec<Difference> {
    let mut roots = [Difference { aspect: Aspect::Depth, yours: you.depth, theirs: them.depth }, Difference { aspect: Aspect::Reach, yours: you.reach, theirs: them.reach }];
    roots.sort_by(|a, b| b.size().total_cmp(&a.size()));
    roots.into_iter().chain([Difference { aspect: Aspect::Height, yours: you.height, theirs: them.height }]).filter(|d| d.size() > 0.3).collect()
}

fn far(m: f32) -> String {
    if m < 1.0 { format!("{:.0} cm", m * 100.0) } else { format!("{m:.1} m") }
}

pub fn difference(d: &Difference) -> String {
    let (yours, theirs) = (far(d.yours), far(d.theirs));
    match d.aspect {
        Aspect::Depth => format!("Its roots lie {theirs} deep on average. Yours lie {yours} deep. {}", nudge(d)),
        Aspect::Reach => format!("Its roots reach {theirs} to the side on average. Yours reach {yours}. {}", nudge(d)),
        Aspect::Height => format!("It is {theirs} tall, and you are {yours}. {}", nudge(d)),
    }
}

/// What to do about a difference.
pub fn nudge(d: &Difference) -> &'static str {
    match (d.aspect, d.theirs > d.yours) {
        (Aspect::Depth, true) => "Send yours down.",
        (Aspect::Depth, false) => "Keep yours closer to the surface.",
        (Aspect::Reach, true) => "Spread yours out.",
        (Aspect::Reach, false) => "Keep yours closer to the stem.",
        (Aspect::Height, true) => "Keep climbing.",
        (Aspect::Height, false) => "Put more into roots and leaves instead of height.",
    }
}

/// What the ground is like where a species lives, in one line that hints at its needs.
pub fn habitat(h: Habitat) -> (&'static str, &'static str) {
    match h {
        Habitat::Loam => ("Deep loam", "The topsoil dries out between rains. Steady water lies far below."),
        Habitat::Sand => ("Thin sand over rock", "Rain drains away fast, and hard rock lies just below the surface."),
        Habitat::Peat => ("Wet peat", "Water is close to the surface, and roots in soaked soil suffocate."),
    }
}

/// How the mature trees of a habitat manage, for when none are left to measure.
fn habitat_lesson(h: Habitat) -> &'static str {
    match h {
        Habitat::Loam => "On deep loam, water lies far below. Look at how old trees there reach it.",
        Habitat::Sand => "Rock stops roots going down on sand. Look at how old trees there use the ground beside them.",
        Habitat::Peat => "Deep roots drown in peat. Look at how old trees there keep theirs near the surface.",
    }
}

/// What is about to kill the plant.
#[derive(Clone, Debug, PartialEq)]
pub struct Danger {
    /// Near death, and not just in trouble.
    pub urgent: bool,
    pub title: String,
    pub advice: String,
}

pub struct Vitals {
    pub health: f32,
    /// Health lost in the last hour.
    pub loss: f32,
    pub sugar: f32,
    /// A tree without its leaves, from autumn to spring.
    pub asleep: bool,
    /// Still a seed with roots, living on what it was given.
    pub leafless: bool,
    pub met: [f32; 5],
    pub height: f32,
    pub wind: f32,
    /// Metres of root for each square metre of leaf.
    pub root_share: f32,
}

pub fn danger(v: &Vitals) -> Option<Danger> {
    let dry = v.met[1] < 0.12;
    let starving = v.sugar <= 0.0;
    if starving && v.leafless {
        return Some(Danger { urgent: true, title: "The food in your seed is used up".into(), advice: "It dies soon unless it opens a leaf.".into() });
    }
    if v.leafless && v.sugar < 4.0 {
        return Some(Danger { urgent: false, title: "The food in your seed is running out".into(), advice: "Keep enough sunlight to open the first leaf.".into() });
    }
    if v.loss > 0.0 && (dry || starving) {
        let left = (v.health / v.loss).ceil() as u32;
        let time = if left >= 48 { format!("about {} days", left / 24) } else { count(left, "hour", "hours") };
        let (title, advice) = if dry {
            ("Your plant is drying out", "Its roots can't find enough water. Wet soil shows in the water view underground.")
        } else if v.asleep {
            ("Your plant is starving", "It has used up what it saved for the winter, and has too few leaves yet to feed it.")
        } else {
            let advice = match limiting(v.met) {
                Some(Need::Light) => "Too little light reaches its leaves to feed it.",
                Some(Need::Water) => "Its leaves lack the water to make sugar.",
                Some(_) => "Without enough minerals its leaves work slowly.",
                None => "It uses more sugar than its leaves make. It needs more leaves for its size.",
            };
            ("Your plant is starving", advice)
        };
        return Some(Danger { urgent: v.health < 0.5, title: format!("{title}. It has {time} left."), advice: advice.into() });
    }
    if v.wind > 7.5 && v.height > 2.0 && v.root_share < 4.0 {
        return Some(Danger {
            urgent: false,
            title: "Storm winds can blow your plant over".into(),
            advice: "It is tall and leafy with few roots to hold it. More roots would steady it.".into(),
        });
    }
    if v.health < 0.35 {
        return Some(Danger {
            urgent: false,
            title: "Your plant is weak".into(),
            advice: "It is recovering, but one more bad day could kill it.".into(),
        });
    }
    None
}

pub fn wind(speed: f32) -> &'static str {
    match speed {
        s if s < 2.5 => "Calm",
        s if s < 4.5 => "Light wind",
        s if s < 7.5 => "Windy",
        s if s < 11.0 => "Storm building",
        _ => "Storm",
    }
}

pub fn sky(env: &Env) -> &'static str {
    match env {
        e if e.hail > 0.0 => "Hail",
        e if e.thunder > 0.2 => "Thunder",
        e if e.snow > 0.75 => "Heavy snow",
        e if e.snow > 0.0 => "Snow",
        e if e.rain > 0.75 => "Heavy rain",
        e if e.rain > 0.0 => "Rain",
        e if e.fog > 0.35 => "Fog",
        e if e.daylight <= 0.0 => if e.cloud > 0.6 { "Cloudy night" } else { "Clear night" },
        e if e.cloud > 0.75 => "Overcast",
        e if e.cloud > 0.4 => "Cloudy",
        e if e.temperature > 29.0 => "Hot sun",
        e if e.daylight < 0.3 => "Low sun",
        _ => "Sunny",
    }
}

pub fn degrees(t: f32) -> String {
    let t = t.round();
    if t < 0.0 { format!("−{:.0}°", -t) } else { format!("{:.0}°", t.abs()) }
}

pub const SEASONS: [&str; 4] = ["Spring", "Summer", "Autumn", "Winter"];

/// Which season it is, from 0 for spring.
pub fn season(env: &Env) -> usize {
    (env.season as usize).min(3)
}

pub fn season_day(env: &Env) -> String {
    format!("{}, day {} of {SEASON}", SEASONS[season(env)], env.tick / DAY % SEASON + 1)
}

/// What a coming day will be like.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Outlook {
    pub low: f32,
    pub high: f32,
    pub sky: &'static str,
    /// Worth getting ready for.
    pub rough: bool,
}

pub fn outlook(hours: &[Env]) -> Outlook {
    let most = |f: fn(&Env) -> f32| hours.iter().map(f).fold(0.0, f32::max);
    let sum = |f: fn(&Env) -> f32| hours.iter().map(f).sum::<f32>();
    let (sky, rough) = match () {
        _ if most(|e| e.hail) > 0.0 => ("Hail", true),
        _ if most(|e| e.thunder) > 0.2 => ("Thunder", true),
        _ if most(|e| e.wind) > 11.0 => ("Storm", true),
        _ if sum(|e| e.snow) > 1.5 => ("Snow", false),
        _ if sum(|e| e.rain) > 1.5 => ("Rain", false),
        _ if hours.iter().all(|e| e.temperature < 1.0) => ("Frost", false),
        _ if most(|e| e.temperature) > 30.0 => ("Hot", false),
        _ if most(|e| e.fog) > 0.5 => ("Fog", false),
        _ if sum(|e| e.cloud) > hours.len() as f32 * 0.55 => ("Cloudy", false),
        _ => ("Sunny", false),
    };
    let ends = |t: f32, pick: fn(f32, f32) -> f32| hours.iter().map(|e| e.temperature).fold(t, pick);
    Outlook { low: ends(f32::MAX, f32::min), high: ends(f32::MIN, f32::max), sky, rough }
}

/// What a new season asks of the player's plant.
pub fn season_news(season: usize, evergreen: bool) -> &'static str {
    match (season, evergreen) {
        (0, true) => "Spring. The ground warms up, and growth speeds up again.",
        (0, false) => "Spring. New leaves open on what your tree has saved.",
        (1, _) => "Summer. Long days bring the most sunlight, and dry spells.",
        (2, true) => "Autumn. The days grow shorter, and storms are more common.",
        (2, false) => "Autumn. Your tree will drop its leaves. Save sunlight for the winter.",
        (_, true) => "Winter. Your needles stay, but in the cold little grows.",
        (_, false) => "Winter. Your tree sleeps, and lives on what it has saved.",
    }
}

/// How the sunlight put by compares with what the winter takes.
pub fn winter_line(store: f32, have: f32) -> String {
    let (need, have) = (amount(0, store), amount(0, have));
    format!("Winter store: {have} of about {need} sunlight")
}

pub fn death(why: u32) -> &'static str {
    match why {
        cause::HUNGER => "It starved. It used more sugar than its leaves could make.",
        cause::THIRST => "It dried out. Its roots couldn't find enough water.",
        cause::WIND => "A storm blew it over. Its roots couldn't hold it.",
        cause::SEED_FAILED => "The seed never sprouted.",
        cause::LIGHTNING => "Lightning killed it.",
        _ => "It was cut down.",
    }
}

/// How a neighbour died, for the event feed.
pub fn short_death(why: u32) -> &'static str {
    match why {
        cause::HUNGER => "starved",
        cause::THIRST => "died of thirst",
        cause::WIND => "was blown over",
        cause::LIGHTNING => "was killed by lightning",
        _ => "died",
    }
}

/// One thing to try next time, from comparing the plant with adults of its kind.
pub fn lesson(you: &Shape, adults: Option<&Shape>, home: Habitat) -> String {
    let Some(them) = adults else { return habitat_lesson(home).into() };
    let ways = |d: &Difference| match d.aspect {
        Aspect::Depth => format!("The roots of mature trees of its kind lie {} deep on average, and yours lay {}.", far(d.theirs), far(d.yours)),
        Aspect::Reach => format!("The roots of mature trees of its kind reach {} to the side on average, and yours reached {}.", far(d.theirs), far(d.yours)),
        Aspect::Height => String::new(),
    };
    match compare(you, them).first() {
        Some(d) if d.aspect != Aspect::Height => format!("{} {}", ways(d), nudge(d).replace("yours", "them")),
        _ => "Its roots ran where the mature trees of its kind have theirs. Reach the mineral patches there sooner, and upgrade the roots inside them.".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEEP: Shape = Shape { root_slope: 1.5, root_share: 5.0, crown_slope: 3.0, bareness: 3.0, roots_formed: true, crown_formed: true, depth: 2.4, reach: 1.6, height: 6.0, length: 60.0 };
    const WIDE: Shape = Shape { root_slope: 0.25, depth: 0.6, reach: 3.5, ..DEEP };

    #[test]
    fn the_lowest_need_limits() {
        assert_eq!(limiting([0.9, 0.3, 0.6, 1.0, 1.0]), Some(Need::Water));
        assert_eq!(limiting([0.4, 0.5, 0.6, 1.0, 1.0]), Some(Need::Light));
        assert_eq!(limiting([0.9, 0.95, 1.0, 0.88, 0.9]), None);
        assert!(limiting_text(Some(Need::Phosphorus)).contains("phosphorus"));
    }

    #[test]
    fn root_habits_read_differently() {
        assert!(root_habit(&DEEP).contains("deep"));
        assert!(root_habit(&WIDE).contains("wide"));
        assert!(root_habit(&Shape { root_share: 9.0, ..DEEP }).contains("a lot of root"));
        assert!(root_habit(&Shape { roots_formed: false, ..DEEP }).contains("too young"));
    }

    #[test]
    fn comparison_puts_the_roots_first() {
        let found = compare(&Shape { height: 0.5, ..WIDE }, &DEEP);
        assert_eq!(found.iter().map(|d| d.aspect).collect::<Vec<_>>(), [Aspect::Depth, Aspect::Reach, Aspect::Height]);
        assert_eq!(difference(&found[0]), "Its roots lie 2.4 m deep on average. Yours lie 60 cm deep. Send yours down.");
        assert!(compare(&DEEP, &DEEP).is_empty());
    }

    #[test]
    fn the_lesson_follows_the_comparison() {
        assert!(lesson(&DEEP, Some(&WIDE), Habitat::Sand).contains("closer to the surface"));
        assert!(lesson(&WIDE, Some(&WIDE), Habitat::Sand).contains("ran where"));
        assert!(lesson(&WIDE, None, Habitat::Sand).contains("Rock"));
    }

    #[test]
    fn amounts_are_whole_numbers() {
        assert_eq!(amount(0, 1.24), "12");
        assert_eq!(amount(3, 0.004), "<1");
        assert_eq!(amount(2, 0.0), "0");
        assert_eq!(amount(2, 180.0), "18k");
    }

    #[test]
    fn danger_names_the_reason_and_the_time_left() {
        let fine = Vitals { leafless: false, asleep: false, health: 1.0, loss: 0.0, sugar: 5.0, met: [1.0; 5], height: 1.0, wind: 3.0, root_share: 5.0 };
        assert_eq!(danger(&fine), None);
        let dry = danger(&Vitals { health: 0.4, loss: 0.01, met: [1.0, 0.0, 1.0, 1.0, 1.0], ..fine }).unwrap();
        assert!(dry.urgent && dry.title.contains("drying out") && dry.title.contains("40 hours"));
        let shaded = danger(&Vitals { health: 0.8, loss: 0.008, sugar: 0.0, met: [0.2, 1.0, 1.0, 1.0, 1.0], ..fine }).unwrap();
        assert!(!shaded.urgent && shaded.advice.contains("light"));
        let winter = danger(&Vitals { health: 0.8, loss: 0.008, sugar: 0.0, asleep: true, ..fine }).unwrap();
        assert!(winter.advice.contains("winter"));
        assert!(danger(&Vitals { wind: 12.0, height: 5.0, root_share: 2.0, ..fine }).unwrap().title.contains("Storm"));
    }

    #[test]
    fn weather_reads_well() {
        let sunny = Env { daylight: 1.0, temperature: 18.4, season: 1.25, tick: 12 * DAY + 5, ..Env::default() };
        assert_eq!((sky(&sunny), degrees(sunny.temperature)), ("Sunny", "18°".to_string()));
        assert_eq!((degrees(-3.6), degrees(-0.2)), ("−4°".to_string(), "0°".to_string()));
        assert_eq!(season_day(&sunny), "Summer, day 3 of 10");
        assert_eq!(sky(&Env { snow: 0.5, ..sunny }), "Snow");
        let day = outlook(&[sunny, Env { rain: 0.9, temperature: 12.0, ..sunny }, Env { rain: 0.9, ..sunny }]);
        assert_eq!((day.sky, day.low, day.high), ("Rain", 12.0, 18.4));
        assert!(outlook(&[Env { wind: 15.0, ..sunny }]).rough);
        assert!(season_news(2, false).contains("Save"));
        assert_eq!(winter_line(40.0, 21.0), "Winter store: 210 of about 400 sunlight");
    }

    #[test]
    fn counts_and_generations_read_well() {
        assert_eq!(count(0, "child", "children"), "no children");
        assert_eq!(count(1, "child", "children"), "1 child");
        assert_eq!(generation(2, false), "2nd generation born here");
        assert_eq!(generation(1, true), "Your child");
        assert_eq!(ordinal(11), "11th");
    }
}
