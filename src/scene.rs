//! Central state: who is present, who is speaking and how each person looks.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::Serialize;

use crate::{
    color::Rgb,
    config::{
        self, Align, BadgeKind, Badges, Canvas, Config, Corner, DEFAULT_SIZE, ImageSource, Layout,
        PersonConfig, Place, Row, Theme, VoiceFlag,
    },
    designs::{self, DesignKind, DesignStore, EMPTY_SCENE, IMAGE_LOOK, SavedDesign},
    i18n::Language,
    images::{Avatar, ImageRef},
    options::{self, LookOption, Value},
    voice::{Participant, VoiceEvent},
};

/// How many people the preview shows when sample people are on.
const SAMPLE_COUNT: usize = 5;
/// Must match the one in overlay/editor.js. Discord IDs only have digits.
const SAMPLE_PREFIX: &str = "sample-";
const SAMPLE_NAMES: [&str; SAMPLE_COUNT] = ["Ana", "Bruno", "Carla", "Diego", "Elena"];

const HUE_STEP: usize = 10;
/// Space around the slots of the free layout.
const MARGIN: i32 = 16;
const SLOT_GAP: i32 = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageSlot {
    Idle,
    Speaking,
    Muted,
    Deafened,
}

/// One change made to a person from the panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    Paint(Rgb),
    /// An option of the look they have now. `None` goes back to the one they got.
    Option(String, Option<Value>),
    /// Another value for every option that tells people apart, from a number.
    MixOptions(u64),
    ResetOptions,
    Source(ImageSource),
    /// ID of a look, `IMAGE_LOOK`, or `None` to follow everyone else.
    Look(Option<String>),
    Image(ImageSlot, Option<String>),
    Jump(bool),
    Color(bool),
    Mirror(bool),
    Hidden(bool),
    Place(Place),
    Size(u32),
    /// Place and size at once, when a corner is dragged.
    Box(Place, u32),
}

/// One change made to the badges from the panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BadgeChange {
    Kind(VoiceFlag, BadgeKind),
    Text(VoiceFlag, String),
    Image(VoiceFlag, String),
    Corner(Corner),
    Size(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Presence {
    speaking: bool,
    muted: bool,
    deafened: bool,
}

#[derive(Clone)]
pub struct Scene {
    config: Config,
    present: HashMap<String, Presence>,
    /// People speaking because of the test button, with the number of active tests.
    simulated: HashMap<String, u32>,
    cached_avatars: HashSet<String>,
}

/// Full scene sent to the overlay on every change.
#[derive(Serialize)]
struct SceneView<'a> {
    canvas: Canvas,
    #[serde(rename = "frameRate")]
    frame_rate: u32,
    layout: Layout,
    /// Scene to load in the isolated frame, which also draws the looks.
    frame: Option<&'a str>,
    people: Vec<PersonView<'a>>,
}

#[derive(Serialize)]
struct PersonView<'a> {
    id: &'a str,
    name: &'a str,
    speaking: bool,
    muted: bool,
    deafened: bool,
    order: u32,
    x: i32,
    y: i32,
    size: u32,
    tint: Rgb,
    jump: bool,
    color: bool,
    mirror: bool,
    look: Option<&'a str>,
    /// Every option of the look, also the ones that nobody changed.
    options: BTreeMap<&'a str, Value>,
    idle: ImageView,
    talk: Option<ImageView>,
    badge: Option<BadgeView<'a>>,
}

/// Has either a URL or a text.
#[derive(Serialize)]
struct BadgeView<'a> {
    url: Option<String>,
    text: Option<&'a str>,
    corner: Corner,
    size: u32,
}

#[derive(Serialize)]
struct ImageView {
    url: String,
    /// Drawn in the red of the base image, which takes the color of the person.
    tinted: bool,
}

/// A person as shown in the panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanelPerson {
    pub id: String,
    pub config: PersonConfig,
    pub present: bool,
    pub speaking: bool,
    pub muted: bool,
    pub deafened: bool,
    pub image: ImageRef,
    /// ID of the look or set that draws them, or `None` if they show their image.
    pub look: Option<String>,
    pub options: Vec<PanelOption>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanelOption {
    pub option: LookOption,
    pub value: Value,
    /// Chosen by the user, and not the one they got.
    pub is_chosen: bool,
}

impl Scene {
    pub fn new(config: Config, cached_avatars: HashSet<String>) -> Self {
        Self {
            config,
            present: HashMap::new(),
            simulated: HashMap::new(),
            cached_avatars,
        }
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    /// Applies a voice event. Returns true if the config changed and must be saved.
    pub fn apply(&mut self, event: &VoiceEvent) -> bool {
        match event {
            VoiceEvent::Connected { .. } | VoiceEvent::AuthorizationRequired => false,
            VoiceEvent::Disconnected { .. } => {
                self.present.clear();
                false
            }
            VoiceEvent::ChannelChanged { participants, .. } => {
                self.present.clear();
                let mut changed = false;
                for person in participants {
                    changed |= self.add(person);
                }
                changed
            }
            VoiceEvent::Joined(person) | VoiceEvent::Updated(person) => self.add(person),
            VoiceEvent::Left { user_id } => {
                self.present.remove(user_id);
                false
            }
            VoiceEvent::SpeakingStarted { user_id } => self.set_speaking(user_id, true),
            VoiceEvent::SpeakingStopped { user_id } => self.set_speaking(user_id, false),
        }
    }

    /// Returns true if something changed.
    pub fn edit(&mut self, id: &str, change: Change) -> bool {
        let canvas = self.config.canvas;
        if let Change::Look(Some(look)) = &change
            && !self.config.is_person_look(look)
        {
            return false;
        }
        // Someone who picks an image expects to see it, even if a look was drawn instead.
        let must_show_image = matches!(change, Change::Source(_) | Change::Image(_, Some(_)))
            && self
                .config
                .people
                .get(id)
                .and_then(|person| self.look_of(person))
                .is_some_and(|look| !self.shows_image(look));
        let common = self.config.set.as_ref().or(self.config.look.as_ref());
        let image_look = common.map(|_| IMAGE_LOOK.to_owned());
        let look = self.config.people.get(id).and_then(|person| {
            let look = self.look_of(person)?;
            Some((look.to_owned(), self.options_of(look).to_vec()))
        });
        let Some(person) = self.config.people.get_mut(id) else {
            return false;
        };
        let before = person.clone();
        if must_show_image {
            person.look = image_look;
        }
        match change {
            Change::Paint(paint) => {
                person.paint = Some(paint);
                // New people get a hue far from the ones in use.
                person.hue = paint.hue().unwrap_or(person.hue);
            }
            Change::Option(option, value) => {
                let Some((look, options)) = look else {
                    return false;
                };
                let is_known = options.iter().any(|known| {
                    known.id == option && value.as_ref().is_none_or(|value| known.accepts(value))
                });
                if !is_known {
                    return false;
                }
                let values = person.options.entry(look).or_default();
                match value {
                    Some(value) => drop(values.insert(option, value)),
                    None => drop(values.remove(&option)),
                }
            }
            Change::MixOptions(seed) => {
                let Some((look, options)) = look else {
                    return false;
                };
                let values = person.options.entry(look).or_default();
                for option in options.iter().filter(|option| option.is_varied()) {
                    let seed = options::spread(&seed.to_string(), &option.id);
                    values.insert(option.id.clone(), option.surprise(seed));
                }
            }
            Change::ResetOptions => {
                if let Some((look, _)) = look {
                    person.options.remove(&look);
                }
            }
            Change::Source(source) => person.source = source,
            Change::Look(look) => person.look = look,
            Change::Image(ImageSlot::Idle, file) => {
                person.source = if file.is_some() {
                    ImageSource::Custom
                } else {
                    ImageSource::Avatar
                };
                person.idle_image = file;
            }
            Change::Image(ImageSlot::Speaking, file) => person.speaking_image = file,
            Change::Image(ImageSlot::Muted, file) => person.muted_image = file,
            Change::Image(ImageSlot::Deafened, file) => person.deafened_image = file,
            Change::Jump(jump) => person.jump = jump,
            Change::Color(color) => person.color = color,
            Change::Mirror(mirror) => person.mirror = mirror,
            Change::Hidden(hidden) => person.hidden = hidden,
            Change::Place(place) => person.place = Some(keep_reachable(place, person.size, canvas)),
            Change::Size(size) => {
                person.size = config::clamp_size(size);
                person.place = person
                    .place
                    .map(|place| keep_reachable(place, person.size, canvas));
            }
            Change::Box(place, size) => {
                person.size = config::clamp_size(size);
                person.place = Some(keep_reachable(place, person.size, canvas));
            }
        }
        *person != before
    }

    pub fn edit_badges(&mut self, change: BadgeChange) {
        let badges = &mut self.config.badges;
        match change {
            BadgeChange::Kind(flag, kind) => badges.get_mut(flag).kind = kind,
            BadgeChange::Text(flag, text) => badges.get_mut(flag).text = text,
            BadgeChange::Image(flag, file) => {
                let badge = badges.get_mut(flag);
                badge.kind = BadgeKind::Image;
                badge.image = Some(file);
            }
            BadgeChange::Corner(corner) => badges.corner = corner,
            BadgeChange::Size(size) => badges.size = size,
        }
        badges.normalize();
    }

    pub fn set_frame_rate(&mut self, rate: u32) {
        if config::FRAME_RATES.contains(&rate) {
            self.config.frame_rate = rate;
        }
    }

    pub fn set_preview(&mut self, preview: bool) {
        self.config.preview = preview;
    }

    pub fn set_layout(&mut self, layout: Layout) {
        self.config.layout = layout;
    }

    pub fn set_theme(&mut self, theme: Theme) {
        self.config.theme = theme;
    }

    pub fn set_language(&mut self, language: Language) {
        self.config.language = Some(language);
    }

    pub fn set_row(&mut self, row: Row) {
        self.config.row = row.clamped();
    }

    pub fn set_canvas(&mut self, canvas: Canvas) {
        self.config.canvas = canvas.clamped();
        for person in self.config.people.values_mut() {
            person.place = person
                .place
                .map(|place| keep_reachable(place, person.size, self.config.canvas));
        }
    }

    /// Adds a look that only one person uses.
    pub fn save_look_for(&mut self, design: SavedDesign, person: &str) {
        let look = design.id.clone();
        self.config.designs.push(design);
        self.edit(person, Change::Look(Some(look)));
    }

    /// Adds a saved design. It keeps the uses of the one it replaces, or is used right away.
    /// Returns the ID of the replaced one, if any.
    pub fn save_design(&mut self, design: SavedDesign, replaces: Option<&str>) -> Option<String> {
        let (id, kind) = (design.id.clone(), design.kind);
        let old = replaces
            .and_then(|id| self.config.designs.iter_mut().find(|old| old.id == id))
            .map(|old| std::mem::replace(old, design.clone()).id);
        let was_used = old
            .as_deref()
            .is_some_and(|old| self.replace_uses(old, Some(&id)));
        if old.is_none() {
            self.config.designs.push(design);
        }
        if !was_used {
            self.select_design(kind, Some(id));
        }
        old
    }

    pub fn select_design(&mut self, kind: DesignKind, id: Option<String>) {
        let id = id.filter(|id| self.config.has_design(kind, id));
        if kind != DesignKind::Set {
            // Otherwise the set would hide what was just chosen.
            self.config.set = None;
        }
        match kind {
            DesignKind::Scene => self.config.scene = id,
            DesignKind::Look => self.config.look = id,
            DesignKind::Set => {
                if id.is_some() {
                    self.config.layout = Layout::Row;
                }
                self.config.set = id;
            }
        }
    }

    /// Returns false for unknown and built-in designs.
    pub fn remove_design(&mut self, id: &str) -> bool {
        let count = self.config.designs.len();
        self.config.designs.retain(|design| design.id != id);
        let removed = self.config.designs.len() != count;
        if removed {
            self.replace_uses(id, None);
        }
        removed
    }

    /// Returns true if the old design was in use.
    fn replace_uses(&mut self, old: &str, new: Option<&str>) -> bool {
        let config = &mut self.config;
        for person in config.people.values_mut() {
            if let Some(values) = person.options.remove(old)
                && let Some(new) = new
            {
                person.options.insert(new.into(), values);
            }
        }
        let looks = config.people.values_mut().map(|person| &mut person.look);
        let mut used = false;
        for place in looks.chain([&mut config.set, &mut config.scene, &mut config.look]) {
            if place.as_deref() == Some(old) {
                *place = new.map(str::to_owned);
                used = true;
            }
        }
        used
    }

    /// Moves a person some places back or forward, as far as the list goes. Only those who are
    /// also in the channel count, or also out of it, because the panel lists them apart.
    pub fn move_person(&mut self, id: &str, places: i32) {
        let present = self.present.contains_key(id);
        let mut listed = self.config.ordered_ids();
        listed.retain(|other| self.present.contains_key(other) == present);
        let Some(index) = listed.iter().position(|other| other == id) else {
            return;
        };
        let target = (index as i32)
            .saturating_add(places)
            .clamp(0, listed.len() as i32 - 1);
        self.take_place(id, &listed[target as usize]);
    }

    /// Gives a person the place of another one, who moves aside.
    pub fn take_place(&mut self, id: &str, other: &str) {
        let mut ids = self.config.ordered_ids();
        let position = |wanted: &str| ids.iter().position(|id| id == wanted);
        let (Some(from), Some(to)) = (position(id), position(other)) else {
            return;
        };
        let moved = ids.remove(from);
        ids.insert(to, moved);
        self.config.set_order(&ids);
    }

    /// Forgets a person with all their settings. People in the channel cannot be removed.
    pub fn remove_person(&mut self, id: &str) -> Option<PersonConfig> {
        if self.present.contains_key(id) {
            return None;
        }
        let removed = self.config.people.remove(id)?;
        self.simulated.remove(id);
        let ids = self.config.ordered_ids();
        self.config.set_order(&ids);
        Some(removed)
    }

    pub fn start_simulation(&mut self, id: &str) {
        *self.simulated.entry(id.into()).or_default() += 1;
    }

    pub fn stop_simulation(&mut self, id: &str) {
        if let Some(count) = self.simulated.get_mut(id) {
            *count -= 1;
            if *count == 0 {
                self.simulated.remove(id);
            }
        }
    }

    pub fn uses_custom_image(&self, file: &str) -> bool {
        let badges = &self.config.badges;
        let people = self.config.people.values();
        people
            .flat_map(PersonConfig::images)
            .chain([badges.muted.image.clone(), badges.deafened.image.clone()])
            .flatten()
            .any(|used| used == file)
    }

    pub fn missing_avatars(&self) -> Vec<Avatar> {
        self.config
            .people
            .iter()
            .filter(|(_, person)| person.source == ImageSource::Avatar)
            .filter_map(|(id, person)| Avatar::new(id, person.avatar.as_deref()))
            .filter(|avatar| !self.cached_avatars.contains(&avatar.file))
            .collect()
    }

    pub fn set_cached_avatars(&mut self, cached: HashSet<String>) {
        self.cached_avatars = cached;
    }

    pub fn to_json(&self) -> String {
        let places = self.places(&self.shown_ids(true));
        let people = self
            .config
            .people
            .iter()
            .filter(|(id, _)| places.contains_key(*id))
            .map(|(id, person)| {
                let place = places[id];
                let presence = self.present.get(id).copied().unwrap_or_default();
                let look = self.look_of(person);
                // Someone with an image for this moment needs no icon.
                let state_image = look
                    .is_none_or(|look| self.shows_image(look))
                    .then(|| state_image(person, presence))
                    .flatten();
                PersonView {
                    id,
                    name: &person.name,
                    speaking: self.is_speaking(id),
                    muted: presence.muted,
                    deafened: presence.deafened,
                    order: person.order,
                    x: place.x,
                    y: place.y,
                    size: person.size,
                    tint: person.tint(),
                    jump: person.jump,
                    color: person.color,
                    mirror: person.mirror,
                    // The set draws everyone without a look of their own.
                    look: look.filter(|look| self.config.set.as_deref() != Some(*look)),
                    options: look
                        .map(|look| self.person_options(id, person, look))
                        .into_iter()
                        .flatten()
                        .map(|(option, value, _)| (option.id.as_str(), value))
                        .collect(),
                    badge: if state_image.is_some() {
                        None
                    } else {
                        view_badge(&self.config.badges, presence)
                    },
                    idle: view_image(state_image.unwrap_or_else(|| self.idle_image(id, person))),
                    talk: person
                        .speaking_image
                        .clone()
                        .map(|file| view_image(ImageRef::Custom(file))),
                }
            })
            .collect();
        let view = SceneView {
            canvas: self.config.canvas,
            frame_rate: self.config.frame_rate,
            layout: self.config.layout,
            frame: self.frame(),
            people,
        };
        serde_json::to_string(&view).expect("the scene always serializes")
    }

    /// The scene completed with sample people. At every step another one speaks. They are never
    /// saved.
    pub fn sample_json(&self, step: usize) -> String {
        let mut scene = self.clone();
        let mut samples: Vec<_> = self
            .shown_ids(false)
            .into_iter()
            .filter(|id| !self.is_visible(id))
            .collect();
        let room = SAMPLE_COUNT.saturating_sub(self.shown_ids(true).len());
        // In the free layout, everyone must be there to be placed.
        if self.config.layout == Layout::Row {
            samples.truncate(room);
        }
        for id in &samples {
            scene.present.insert(id.clone(), Presence::default());
        }
        for name in SAMPLE_NAMES.iter().take(room.saturating_sub(samples.len())) {
            let id = format!("{SAMPLE_PREFIX}{name}");
            scene.add(&Participant {
                id: id.clone(),
                display_name: (*name).into(),
                avatar: None,
                muted: false,
                deafened: false,
            });
            samples.push(id);
        }
        // One is muted, to show the icon. The others take turns.
        if samples.len() > 2
            && let Some(muted) = samples.pop().and_then(|id| scene.present.get_mut(&id))
        {
            muted.muted = true;
        }
        if let Some(speaker) = samples.get(step % samples.len().max(1)) {
            scene.set_speaking(speaker, true);
        }
        scene.to_json()
    }

    /// Everyone known, in order.
    pub fn panel_people(&self) -> Vec<PanelPerson> {
        self.config
            .ordered_ids()
            .into_iter()
            .map(|id| {
                let config = self.config.people[&id].clone();
                let presence = self.present.get(&id).copied().unwrap_or_default();
                PanelPerson {
                    present: self.present.contains_key(&id),
                    speaking: self.is_speaking(&id),
                    muted: presence.muted,
                    deafened: presence.deafened,
                    image: self.idle_image(&id, &config),
                    look: self
                        .look_of(&config)
                        .filter(|look| *look != IMAGE_LOOK)
                        .map(str::to_owned),
                    options: self
                        .look_of(&config)
                        .map(|look| self.person_options(&id, &config, look))
                        .into_iter()
                        .flatten()
                        .map(|(option, value, is_chosen)| PanelOption {
                            option: option.clone(),
                            value,
                            is_chosen,
                        })
                        .collect(),
                    config,
                    id,
                }
            })
            .collect()
    }

    /// People who are not hidden, in order. Optionally, only those in the overlay now.
    fn shown_ids(&self, only_visible: bool) -> Vec<String> {
        self.config
            .ordered_ids()
            .into_iter()
            .filter(|id| !self.config.people[id].hidden)
            .filter(|id| !only_visible || self.is_visible(id))
            .collect()
    }

    fn places(&self, ids: &[String]) -> HashMap<String, Place> {
        match self.config.layout {
            Layout::Row => {
                let sizes: Vec<_> = ids
                    .iter()
                    .map(|id| self.config.people[id].size as i32)
                    .collect();
                let places = row_places(&sizes, self.config.row, self.config.canvas);
                ids.iter().cloned().zip(places).collect()
            }
            Layout::Free => ids
                .iter()
                .map(|id| (id.clone(), self.free_place(&self.config.people[id])))
                .collect(),
        }
    }

    /// People who were never dragged get a slot on a grid.
    fn free_place(&self, person: &PersonConfig) -> Place {
        person.place.unwrap_or_else(|| {
            let canvas = self.config.canvas;
            let step = DEFAULT_SIZE as i32 + SLOT_GAP;
            let columns = ((canvas.width as i32 - 2 * MARGIN + SLOT_GAP) / step).max(1);
            let order = person.order as i32;
            let place = Place {
                x: MARGIN + order % columns * step,
                y: canvas.height as i32 - MARGIN - DEFAULT_SIZE as i32 - order / columns * step,
            };
            keep_reachable(place, person.size, canvas)
        })
    }

    /// Falls back to the base image while the chosen one is not available.
    fn idle_image(&self, id: &str, person: &PersonConfig) -> ImageRef {
        match person.source {
            ImageSource::Base => ImageRef::Base,
            ImageSource::Custom => person
                .idle_image
                .clone()
                .map_or(ImageRef::Base, ImageRef::Custom),
            ImageSource::Avatar => Avatar::new(id, person.avatar.as_deref())
                .filter(|avatar| self.cached_avatars.contains(&avatar.file))
                .map_or(ImageRef::Base, |avatar| ImageRef::Avatar(avatar.file)),
        }
    }

    /// What draws a person: their own look, or the set or look of everyone.
    fn look_of<'a>(&'a self, person: &'a PersonConfig) -> Option<&'a str> {
        let config = &self.config;
        person
            .look
            .as_deref()
            .or(config.set.as_deref())
            .or(config.look.as_deref())
    }

    /// What can be changed in a look.
    fn options_of(&self, look: &str) -> &[LookOption] {
        if let Some(design) = designs::built_in(look) {
            return design.options();
        }
        let mut designs = self.config.designs.iter();
        designs
            .find(|design| design.id == look)
            .map_or(&[], |design| &design.options)
    }

    /// Every option of a look with the value of a person, and whether they chose it.
    fn person_options<'a>(
        &'a self,
        id: &str,
        person: &PersonConfig,
        look: &str,
    ) -> Vec<(&'a LookOption, Value, bool)> {
        let chosen = person.options.get(look);
        self.options_of(look)
            .iter()
            .map(|option| {
                let chosen = chosen.and_then(|values| values.get(&option.id));
                let is_chosen = chosen.is_some_and(|value| option.accepts(value));
                (option, option.value(id, chosen), is_chosen)
            })
            .collect()
    }

    /// Reads the saved designs again and returns the ones without pictures.
    pub fn refresh_designs(&mut self, store: &DesignStore) -> Vec<SavedDesign> {
        let designs = &mut self.config.designs;
        for design in designs.iter_mut() {
            store.refresh(design);
        }
        designs
            .iter()
            .filter(|design| !design.captured)
            .cloned()
            .collect()
    }

    /// Unknown looks count as drawings.
    fn shows_image(&self, look: &str) -> bool {
        look == IMAGE_LOOK
            || designs::built_in(look).is_some_and(designs::BuiltIn::shows_image)
            || self
                .config
                .designs
                .iter()
                .any(|design| design.id == look && design.traits.shows_image)
    }

    /// Depends only on the settings, so the frame does not reload when people come and go.
    fn frame(&self) -> Option<&str> {
        let config = &self.config;
        let uses_looks = config.look.is_some()
            || config.people.values().any(|person| {
                person
                    .look
                    .as_deref()
                    .is_some_and(|look| look != IMAGE_LOOK)
            });
        config
            .set
            .as_deref()
            .or(config.scene.as_deref())
            .or(uses_looks.then_some(EMPTY_SCENE))
    }

    fn is_visible(&self, id: &str) -> bool {
        self.present.contains_key(id) || self.simulated.contains_key(id)
    }

    fn is_speaking(&self, id: &str) -> bool {
        self.present.get(id).is_some_and(|person| person.speaking)
            || self.simulated.contains_key(id)
    }

    fn add(&mut self, person: &Participant) -> bool {
        let presence = self.present.entry(person.id.clone()).or_default();
        presence.muted = person.muted;
        presence.deafened = person.deafened;
        if let Some(known) = self.config.people.get_mut(&person.id) {
            if known.name == person.display_name && known.avatar == person.avatar {
                return false;
            }
            known.name.clone_from(&person.display_name);
            known.avatar.clone_from(&person.avatar);
            return true;
        }
        let settings = PersonConfig {
            name: person.display_name.clone(),
            avatar: person.avatar.clone(),
            hue: pick_hue(self.config.people.values().map(|person| person.hue)),
            order: self.config.people.len() as u32,
            ..PersonConfig::default()
        };
        self.config.people.insert(person.id.clone(), settings);
        true
    }

    fn set_speaking(&mut self, user_id: &str, speaking: bool) -> bool {
        if let Some(present) = self.present.get_mut(user_id) {
            present.speaking = speaking;
        }
        false
    }
}

/// Only the base image is recolored.
fn view_image(image: ImageRef) -> ImageView {
    ImageView {
        url: image.url(),
        tinted: image == ImageRef::Base,
    }
}

/// Their image for being muted or deafened, if they have one.
fn state_image(person: &PersonConfig, presence: Presence) -> Option<ImageRef> {
    let file = match presence {
        Presence { deafened: true, .. } => &person.deafened_image,
        Presence { muted: true, .. } => &person.muted_image,
        _ => &None,
    };
    file.clone().map(ImageRef::Custom)
}

/// Deafened people are also muted, so only the most important badge is shown.
fn view_badge(badges: &Badges, presence: Presence) -> Option<BadgeView<'_>> {
    let flag = match presence {
        Presence { deafened: true, .. } => VoiceFlag::Deafened,
        Presence { muted: true, .. } => VoiceFlag::Muted,
        _ => return None,
    };
    let badge = badges.get(flag);
    let icon = match flag {
        VoiceFlag::Muted => "/overlay/badges/muted.svg",
        VoiceFlag::Deafened => "/overlay/badges/deafened.svg",
    };
    let (url, text) = match badge.kind {
        BadgeKind::Hidden => return None,
        BadgeKind::Icon => (Some(icon.to_owned()), None),
        BadgeKind::Text => (None, Some(badge.text.as_str())),
        BadgeKind::Image => (
            // Without an image yet, the icon is better than nothing.
            Some(
                badge
                    .image
                    .clone()
                    .map_or_else(|| icon.to_owned(), |file| ImageRef::Custom(file).url()),
            ),
            None,
        ),
    };
    Some(BadgeView {
        url,
        text,
        corner: badges.corner,
        size: badges.size,
    })
}

/// Places people of these sizes one after another. Those who do not fit start a new line,
/// further from the edge.
fn row_places(sizes: &[i32], row: Row, canvas: Canvas) -> Vec<Place> {
    let (width, height) = (canvas.width as i32, canvas.height as i32);
    // Lines grow along the main axis and pile up along the cross axis.
    let (main_length, cross_length, main_align, cross_align) = if row.is_column {
        (height, width, row.vertical, row.horizontal)
    } else {
        (width, height, row.horizontal, row.vertical)
    };
    let start_of = |align: Align, length: i32, available: i32, margin: i32| match align {
        Align::Start => margin,
        Align::Center => (available - length) / 2,
        Align::End => available - margin - length,
    };

    // A negative margin only cuts people against the edge where the line stands.
    let main_margin = row.margin.max(0);

    let mut lines: Vec<(Vec<usize>, i32)> = Vec::new();
    let mut indexes: Vec<_> = (0..sizes.len()).collect();
    if row.reversed {
        indexes.reverse();
    }
    for index in indexes {
        match lines.last_mut() {
            Some((line, length))
                if *length + row.gap + sizes[index] <= main_length - 2 * main_margin =>
            {
                line.push(index);
                *length += row.gap + sizes[index];
            }
            _ => lines.push((vec![index], sizes[index])),
        }
    }

    let thickness_of = |line: &[usize]| line.iter().map(|&index| sizes[index]).max().unwrap_or(0);
    let total = lines
        .iter()
        .map(|(line, _)| thickness_of(line) + row.gap)
        .sum::<i32>()
        - row.gap;
    let mut offset = 0;
    let mut places = vec![Place { x: 0, y: 0 }; sizes.len()];
    for (line, length) in &lines {
        let thickness = thickness_of(line);
        let from_start = if cross_align == Align::End {
            total - offset - thickness
        } else {
            offset
        };
        let line_start = start_of(cross_align, total, cross_length, row.margin) + from_start;
        let mut main = start_of(main_align, *length, main_length, main_margin);
        for &index in line {
            let size = sizes[index];
            let cross = line_start
                + match cross_align {
                    Align::Start => 0,
                    Align::Center => (thickness - size) / 2,
                    Align::End => thickness - size,
                };
            places[index] = if row.is_column {
                Place { x: cross, y: main }
            } else {
                Place { x: main, y: cross }
            };
            main += size + row.gap;
        }
        offset += thickness + row.gap;
    }
    if row.margin < 0 {
        for (place, &size) in places.iter_mut().zip(sizes) {
            *place = keep_reachable(*place, size as u32, canvas);
        }
    }
    places
}

/// Keeps a part inside the canvas, so nobody gets lost outside. The rest can be cut by the edge.
/// Must match `partInside` in overlay/editor.js.
fn keep_reachable(place: Place, size: u32, canvas: Canvas) -> Place {
    let size = size as i32;
    let inside = (size * 15 / 100).max(40.min(size / 2));
    Place {
        x: place.x.clamp(inside - size, canvas.width as i32 - inside),
        y: place.y.clamp(inside - size, canvas.height as i32 - inside),
    }
}

/// Picks the hue with the most room around it.
fn pick_hue(used: impl Iterator<Item = u16>) -> u16 {
    let used: Vec<u16> = used.map(|hue| hue % 360).collect();
    let crowding = |candidate: u16| -> f64 {
        used.iter()
            .map(|&hue| {
                let gap = candidate.abs_diff(hue);
                let distance = f64::from(gap.min(360 - gap));
                1.0 / (distance + 1.0).powi(2)
            })
            .sum()
    };
    (0..360)
        .step_by(HUE_STEP)
        .min_by(|&a, &b| crowding(a).total_cmp(&crowding(b)))
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;

    fn person(id: &str, name: &str) -> Participant {
        Participant {
            id: id.into(),
            display_name: name.into(),
            avatar: None,
            muted: false,
            deafened: false,
        }
    }

    fn scene_with(people: &[(&str, &str)]) -> Scene {
        let mut scene = Scene::new(Config::default(), HashSet::new());
        for (id, name) in people {
            assert!(scene.apply(&VoiceEvent::Joined(person(id, name))));
        }
        scene
    }

    fn save_design(scene: &mut Scene, kind: DesignKind, id: &str, html: &str) {
        scene.config.designs.push(designs::SavedDesign {
            id: id.into(),
            name: id.into(),
            kind,
            traits: designs::Traits::of(html),
            options: options::read(html).unwrap(),
            captured: false,
        });
    }

    fn people(scene: &Scene) -> Vec<Value> {
        let view: Value = serde_json::from_str(&scene.to_json()).unwrap();
        view["people"].as_array().unwrap().clone()
    }

    #[test]
    fn keeps_the_color_when_a_person_comes_back() {
        let mut scene = scene_with(&[("1", "Ana"), ("2", "Beto")]);
        let hue = people(&scene)[1]["tint"].clone();
        scene.apply(&VoiceEvent::Left {
            user_id: "2".into(),
        });
        assert_eq!(people(&scene).len(), 1);

        let mut restarted = Scene::new(scene.config().clone(), HashSet::new());
        assert!(!restarted.apply(&VoiceEvent::Joined(person("2", "Beto"))));
        assert!(restarted.apply(&VoiceEvent::Updated(person("2", "Roberto"))));
        assert_eq!(people(&restarted)[0]["tint"], hue);
    }

    #[test]
    fn tracks_speaking_and_clears_on_disconnect() {
        let mut scene = scene_with(&[("1", "Ana")]);
        scene.apply(&VoiceEvent::SpeakingStarted {
            user_id: "1".into(),
        });
        // A mute change must not interrupt the speaking state.
        scene.apply(&VoiceEvent::Updated(person("1", "Ana")));
        assert_eq!(people(&scene)[0]["speaking"], true);
        scene.apply(&VoiceEvent::Disconnected {
            reason: String::new(),
        });
        assert!(people(&scene).is_empty());
    }

    #[test]
    fn hidden_people_stay_in_the_panel_only() {
        let mut scene = scene_with(&[("1", "Ana")]);
        assert!(scene.edit("1", Change::Hidden(true)));
        assert!(!scene.edit("1", Change::Hidden(true)));
        assert!(people(&scene).is_empty());
        let panel = scene.panel_people();
        assert!(panel[0].present && panel[0].config.hidden);
    }

    #[test]
    fn simulation_shows_absent_people_until_every_test_ends() {
        let mut scene = scene_with(&[("1", "Ana")]);
        scene.apply(&VoiceEvent::Left {
            user_id: "1".into(),
        });
        scene.start_simulation("1");
        scene.start_simulation("1");
        scene.stop_simulation("1");
        assert_eq!(people(&scene)[0]["speaking"], true);
        scene.stop_simulation("1");
        assert!(people(&scene).is_empty());
    }

    #[test]
    fn sample_people_complete_the_scene_without_changing_it() {
        let mut scene = scene_with(&[("1", "Ana"), ("2", "Beto")]);
        scene.apply(&VoiceEvent::Left {
            user_id: "2".into(),
        });
        let sample = |scene: &Scene, step| -> Vec<Value> {
            let view: Value = serde_json::from_str(&scene.sample_json(step)).unwrap();
            view["people"].as_array().unwrap().clone()
        };
        let speaker = |step| {
            let people = sample(&scene, step);
            let mut speakers = people.iter().filter(|person| person["speaking"] == true);
            let id = speakers.next().unwrap()["id"].clone();
            assert!(speakers.next().is_none());
            id
        };
        assert_eq!(sample(&scene, 0).len(), SAMPLE_COUNT);
        assert_eq!(speaker(0), "2");
        assert_eq!(speaker(1), "sample-Ana");
        assert_eq!(speaker(3), "2");
        assert_eq!(people(&scene).len(), 1);
        assert_eq!(scene.config().people.len(), 2);

        for id in 3..10 {
            scene.apply(&VoiceEvent::Joined(person(&id.to_string(), "Caro")));
        }
        scene.apply(&VoiceEvent::Disconnected {
            reason: String::new(),
        });
        assert_eq!(sample(&scene, 0).len(), SAMPLE_COUNT);
        scene.set_layout(Layout::Free);
        assert_eq!(sample(&scene, 0).len(), 9);
    }

    #[test]
    fn only_absent_people_can_be_removed() {
        let mut scene = scene_with(&[("1", "Ana"), ("2", "Beto"), ("3", "Caro")]);
        assert_eq!(scene.remove_person("1"), None);
        scene.apply(&VoiceEvent::Left {
            user_id: "1".into(),
        });
        scene.start_simulation("1");
        assert_eq!(scene.remove_person("1").unwrap().name, "Ana");
        scene.stop_simulation("1");
        assert_eq!(scene.remove_person("1"), None);
        assert_eq!(scene.config().ordered_ids(), ["2", "3"]);
        assert_eq!(scene.config().people["2"].order, 0);
        // Who comes back starts from zero.
        assert!(scene.apply(&VoiceEvent::Joined(person("1", "Ana"))));
        assert_eq!(scene.config().ordered_ids(), ["2", "3", "1"]);
    }

    #[test]
    fn row_is_centered_and_follows_the_order() {
        let mut scene = scene_with(&[("1", "Ana"), ("2", "Beto")]);
        scene.edit("2", Change::Size(100));
        scene.move_person("1", 1);
        scene.move_person("1", 1);
        assert_eq!(scene.panel_people()[0].id, "2");
        let place = |index: usize| {
            let person = &people(&scene)[index];
            (person["x"].clone(), person["y"].clone())
        };
        assert_eq!(place(1), (810.into(), 964.into()));
        assert_eq!(place(0), (910.into(), 864.into()));
    }

    #[test]
    fn moving_skips_people_out_of_the_channel() {
        let mut scene = scene_with(&[("1", "Ana"), ("2", "Beto"), ("3", "Caro")]);
        scene.apply(&VoiceEvent::Left {
            user_id: "2".into(),
        });
        scene.move_person("3", -1);
        assert_eq!(scene.config().ordered_ids(), ["3", "1", "2"]);
        scene.move_person("3", -1);
        assert_eq!(scene.config().ordered_ids(), ["3", "1", "2"]);
        scene.move_person("3", 1);
        assert_eq!(scene.config().ordered_ids(), ["1", "3", "2"]);
        scene.move_person("1", 9);
        assert_eq!(scene.config().ordered_ids(), ["3", "1", "2"]);
    }

    #[test]
    fn a_person_takes_the_place_of_another() {
        let mut scene = scene_with(&[("1", "Ana"), ("2", "Beto"), ("3", "Caro"), ("4", "Dani")]);
        scene.take_place("4", "2");
        assert_eq!(scene.config().ordered_ids(), ["1", "4", "2", "3"]);
        scene.take_place("1", "2");
        assert_eq!(scene.config().ordered_ids(), ["4", "2", "1", "3"]);
        scene.take_place("1", "1");
        scene.take_place("1", "missing");
        assert_eq!(scene.config().ordered_ids(), ["4", "2", "1", "3"]);
    }

    #[test]
    fn row_goes_to_any_side_and_starts_new_lines() {
        let canvas = Canvas {
            width: 1000,
            height: 600,
        };
        let row = Row {
            horizontal: Align::End,
            vertical: Align::Start,
            is_column: false,
            reversed: false,
            gap: 10,
            margin: 20,
        };
        let places = |sizes: &[i32], row: Row| -> Vec<(i32, i32)> {
            let places = row_places(sizes, row, canvas);
            places.iter().map(|place| (place.x, place.y)).collect()
        };
        assert_eq!(places(&[], row), []);
        assert_eq!(places(&[200, 100], row), [(670, 20), (880, 20)]);
        let reversed = Row {
            reversed: true,
            ..row
        };
        assert_eq!(places(&[200, 100], reversed), [(780, 20), (670, 20)]);
        let column = Row {
            is_column: true,
            vertical: Align::Center,
            ..row
        };
        assert_eq!(places(&[200, 100], column), [(780, 145), (880, 355)]);
        // The second line goes above the first one when they stand on the bottom.
        let bottom = Row {
            horizontal: Align::Start,
            vertical: Align::End,
            ..row
        };
        assert_eq!(
            places(&[400, 400, 400], bottom),
            [(20, 180), (430, 180), (20, -230)]
        );
        // A negative margin cuts everyone by the bottom, and nobody by the left.
        let cut = Row {
            margin: -150,
            ..bottom
        };
        assert_eq!(places(&[400, 200], cut), [(0, 350), (410, 550)]);
        let too_much = Row {
            margin: -900,
            ..bottom
        };
        assert_eq!(places(&[400, 200], too_much), [(0, 540), (410, 560)]);
    }

    #[test]
    fn a_set_draws_everyone_without_a_look_of_their_own() {
        let mut scene = scene_with(&[("1", "Ana"), ("2", "Beto")]);
        let view = |scene: &Scene| -> Value { serde_json::from_str(&scene.to_json()).unwrap() };
        save_design(&mut scene, DesignKind::Set, "a1", "");
        scene.select_design(DesignKind::Look, Some("luma".into()));
        scene.edit("2", Change::Look(Some(IMAGE_LOOK.into())));
        scene.set_layout(Layout::Free);
        scene.select_design(DesignKind::Set, Some("a1".into()));
        assert_eq!(view(&scene)["frame"], "a1");
        assert_eq!(view(&scene)["layout"], "row");
        let panel = scene.panel_people();
        assert_eq!(people(&scene)[0]["look"], Value::Null);
        assert_eq!(panel[0].look.as_deref(), Some("a1"));
        // Someone with a look of their own keeps it.
        assert_eq!(people(&scene)[1]["look"], IMAGE_LOOK);
        assert_eq!(panel[1].look, None);
        scene.edit("1", Change::Source(ImageSource::Avatar));
        assert_eq!(people(&scene)[0]["look"], IMAGE_LOOK);
        scene.edit("1", Change::Look(None));

        // Leaving the set brings back what was there before.
        scene.select_design(DesignKind::Set, None);
        assert_eq!(people(&scene)[0]["look"], "luma");
        assert_eq!(people(&scene)[1]["look"], IMAGE_LOOK);
        scene.select_design(DesignKind::Set, Some("a1".into()));
        scene.select_design(DesignKind::Scene, Some("casa".into()));
        assert_eq!(view(&scene)["frame"], "casa");
        assert_eq!(scene.config().set, None);
    }

    #[test]
    fn free_places_stay_reachable() {
        let mut scene = scene_with(&[("1", "Ana")]);
        scene.set_layout(Layout::Free);
        scene.edit("1", Change::Place(Place { x: 9999, y: -9999 }));
        assert_eq!(people(&scene)[0]["x"], 1880);
        assert_eq!(people(&scene)[0]["y"], -160);
        scene.set_canvas(Canvas {
            width: 1280,
            height: 720,
        });
        assert_eq!(people(&scene)[0]["x"], 1240);

        // Big people can be cut more. Making them small again brings them back.
        let place = Place { x: 100, y: 9999 };
        scene.edit("1", Change::Box(place, 1000));
        assert_eq!(people(&scene)[0]["size"], 1000);
        assert_eq!(people(&scene)[0]["y"], 570);
        let place = Place { x: -9999, y: 0 };
        scene.edit("1", Change::Box(place, 1000));
        assert_eq!(people(&scene)[0]["x"], -850);
        scene.edit("1", Change::Size(100));
        assert_eq!(people(&scene)[0]["x"], -60);
    }

    #[test]
    fn images_fall_back_to_the_base_until_available() {
        let mut scene = scene_with(&[("7", "Ana")]);
        scene.edit("7", Change::Source(ImageSource::Avatar));
        assert_eq!(people(&scene)[0]["idle"]["url"], "/images/base.png");
        let missing = scene.missing_avatars();
        scene.set_cached_avatars(HashSet::from([missing[0].file.clone()]));
        assert!(scene.missing_avatars().is_empty());
        let idle = &people(&scene)[0]["idle"];
        assert_eq!(idle["url"], "/images/avatars/7_default.png");

        scene.edit(
            "7",
            Change::Image(ImageSlot::Speaking, Some("a.gif".into())),
        );
        assert_eq!(people(&scene)[0]["talk"]["url"], "/images/custom/a.gif");
        assert!(scene.uses_custom_image("a.gif"));
    }

    #[test]
    fn replacing_a_design_keeps_its_uses_and_removing_it_clears_them() {
        let design = |id: &str, kind| SavedDesign {
            id: id.into(),
            name: "Robot".into(),
            kind,
            traits: designs::Traits::default(),
            options: Vec::new(),
            captured: false,
        };
        let mut scene = scene_with(&[("1", "Ana"), ("2", "Beto")]);
        assert_eq!(
            scene.save_design(design("a1", DesignKind::Look), None),
            None
        );
        assert_eq!(scene.config().look.as_deref(), Some("a1"));
        scene.select_design(DesignKind::Look, None);
        assert!(scene.edit("1", Change::Look(Some("a1".into()))));

        // Only one person used it, so everyone else keeps their images.
        let replaced = scene.save_design(design("a2", DesignKind::Look), Some("a1"));
        assert_eq!(replaced.as_deref(), Some("a1"));
        assert_eq!(scene.config().look, None);
        assert_eq!(scene.config().people["1"].look.as_deref(), Some("a2"));
        assert_eq!(scene.config().designs.len(), 1);

        assert!(!scene.remove_design("luma"));
        assert!(scene.remove_design("a2"));
        assert_eq!(scene.config().people["1"].look, None);
        scene.select_design(DesignKind::Scene, Some("luma".into()));
        assert_eq!(scene.config().scene, None);
    }

    #[test]
    fn choosing_an_image_shows_it_instead_of_a_drawn_look() {
        let mut scene = scene_with(&[("1", "Ana"), ("2", "Beto")]);
        scene.select_design(DesignKind::Look, Some("luma".into()));
        let image = Change::Image(ImageSlot::Speaking, Some("a.webp".into()));
        scene.edit("1", image.clone());
        assert_eq!(people(&scene)[0]["look"], IMAGE_LOOK);
        assert_eq!(people(&scene)[1]["look"], "luma");

        // This look frames the image, so it stays.
        save_design(&mut scene, DesignKind::Look, "a1", "<img data-image>");
        scene.select_design(DesignKind::Look, Some("a1".into()));
        scene.edit("2", image);
        assert_eq!(people(&scene)[1]["look"], "a1");
    }

    #[test]
    fn muted_and_deafened_people_get_a_badge() {
        let mut scene = scene_with(&[("1", "Ana")]);
        assert_eq!(people(&scene)[0]["badge"], Value::Null);
        let mut ana = person("1", "Ana");
        ana.muted = true;
        assert!(!scene.apply(&VoiceEvent::Updated(ana.clone())));
        let badge = &people(&scene)[0]["badge"];
        assert_eq!(badge["url"], "/overlay/badges/muted.svg");
        assert_eq!(badge["corner"], "bottom-right");

        ana.deafened = true;
        scene.apply(&VoiceEvent::Updated(ana));
        scene.edit_badges(BadgeChange::Text(VoiceFlag::Deafened, "zZ".repeat(20)));
        scene.edit_badges(BadgeChange::Kind(VoiceFlag::Deafened, BadgeKind::Text));
        assert_eq!(people(&scene)[0]["badge"]["text"], "zZ".repeat(6));
        scene.edit_badges(BadgeChange::Image(VoiceFlag::Deafened, "z.png".into()));
        assert_eq!(people(&scene)[0]["badge"]["url"], "/images/custom/z.png");
        assert!(scene.uses_custom_image("z.png"));
        scene.edit_badges(BadgeChange::Kind(VoiceFlag::Deafened, BadgeKind::Hidden));
        assert_eq!(people(&scene)[0]["badge"], Value::Null);
    }

    #[test]
    fn an_image_for_being_muted_replaces_the_icon() {
        let mut scene = scene_with(&[("1", "Ana")]);
        let mut ana = person("1", "Ana");
        ana.muted = true;
        scene.apply(&VoiceEvent::Updated(ana.clone()));
        let usual = people(&scene)[0]["idle"]["url"].clone();
        scene.edit("1", Change::Image(ImageSlot::Muted, Some("m.png".into())));
        assert_eq!(people(&scene)[0]["idle"]["url"], "/images/custom/m.png");
        assert_eq!(people(&scene)[0]["badge"], Value::Null);
        // Without one for being deafened, the usual image comes back with its icon.
        ana.deafened = true;
        scene.apply(&VoiceEvent::Updated(ana.clone()));
        assert_eq!(people(&scene)[0]["idle"]["url"], usual);
        assert_eq!(
            people(&scene)[0]["badge"]["url"],
            "/overlay/badges/deafened.svg"
        );
        assert!(scene.uses_custom_image("m.png"));

        // A look that draws the person never shows the image, so the icon stays.
        ana.deafened = false;
        scene.apply(&VoiceEvent::Updated(ana));
        scene.edit("1", Change::Look(Some("luma".into())));
        assert_eq!(
            people(&scene)[0]["badge"]["url"],
            "/overlay/badges/muted.svg"
        );
    }

    #[test]
    fn colors_are_exact() {
        let mut scene = scene_with(&[("1", "Ana")]);
        scene.edit("1", Change::Paint(Rgb([1, 171, 205])));
        assert_eq!(people(&scene)[0]["tint"], "#01abcd");
        assert_eq!(people(&scene)[0]["idle"]["tinted"], true);
        // Grays have no hue, so the last one stays.
        let hue = scene.config().people["1"].hue;
        scene.edit("1", Change::Paint(Rgb([9, 9, 9])));
        assert_eq!(scene.config().people["1"].hue, hue);
    }

    #[test]
    fn options_belong_to_a_person_and_follow_the_look() {
        const LOOK: &str = r##"<script type="application/json" data-options>[
            { "id": "hat", "name": "Hat", "type": "choice", "default": "none",
              "choices": [{ "id": "none", "name": "No" }, { "id": "cap", "name": "Cap" }] }
        ]</script>"##;
        let mut scene = scene_with(&[("1", "Ana"), ("2", "Beto")]);
        let cap = || Some(options::Value::Text("cap".into()));
        assert!(!scene.edit("1", Change::Option("hat".into(), cap())));
        save_design(&mut scene, DesignKind::Look, "a1", LOOK);
        scene.select_design(DesignKind::Look, Some("a1".into()));
        assert_eq!(people(&scene)[0]["options"]["hat"], "none");
        assert!(scene.edit("1", Change::Option("hat".into(), cap())));
        assert!(!scene.edit("1", Change::Option("shoes".into(), cap())));
        assert!(!scene.edit(
            "1",
            Change::Option("hat".into(), Some(options::Value::Number(3)))
        ));
        assert_eq!(people(&scene)[0]["options"]["hat"], "cap");
        assert_eq!(people(&scene)[1]["options"]["hat"], "none");
        assert!(scene.panel_people()[0].options[0].is_chosen);

        // A new version of the look keeps what was chosen.
        let mut newer = scene.config().designs[0].clone();
        newer.id = "a2".into();
        scene.save_design(newer, Some("a1"));
        assert_eq!(people(&scene)[0]["options"]["hat"], "cap");
        scene.edit("1", Change::ResetOptions);
        assert_eq!(people(&scene)[0]["options"]["hat"], "none");

        let mut own = scene.config().designs[0].clone();
        own.id = "a3".into();
        scene.save_look_for(own, "2");
        assert_eq!(scene.config().look.as_deref(), Some("a2"));
        assert_eq!(people(&scene)[1]["look"], "a3");
    }

    #[test]
    fn scenes_and_looks_combine() {
        let mut scene = scene_with(&[("1", "Ana"), ("2", "Beto")]);
        let view = |scene: &Scene| -> Value { serde_json::from_str(&scene.to_json()).unwrap() };
        assert_eq!(view(&scene)["frame"], Value::Null);
        scene.select_design(DesignKind::Look, Some("luma".into()));
        assert_eq!(view(&scene)["frame"], EMPTY_SCENE);
        scene.select_design(DesignKind::Scene, Some("casa".into()));
        assert!(scene.edit("2", Change::Look(Some(IMAGE_LOOK.into()))));
        assert!(!scene.edit("2", Change::Look(Some("unknown".into()))));
        assert_eq!(view(&scene)["frame"], "casa");
        assert_eq!(people(&scene)[0]["look"], "luma");
        assert_eq!(people(&scene)[1]["look"], IMAGE_LOOK);
        assert_eq!(scene.panel_people()[1].look, None);
    }

    #[test]
    fn hues_are_distinct_for_as_many_people_as_possible() {
        let mut used = Vec::new();
        for _ in 0..36 {
            used.push(pick_hue(used.iter().copied()));
        }
        assert_eq!(used.iter().collect::<HashSet<_>>().len(), 36);
        assert_eq!(used[..2], [0, 180]);
        assert!(pick_hue(used.into_iter()) < 360);
    }
}
