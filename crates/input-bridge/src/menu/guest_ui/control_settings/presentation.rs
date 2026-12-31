//! Draw our own controls in the active panel's native camera and text pass.
use super::{Binding, Guest, Item, Layout, Memory, NativeButton, Navigation, word};
use super::{
    cells,
    page::{self, Label, Role},
};
use crate::menu::guest_ui::{BAND_UI, Camera};
use crate::{game_settings::GameOption, state};

pub(super) struct Presentation {
    placement: super::binding::Placement,
    fade: super::scroll_fade::ScrollFade,
    pool: Vec<NativeButton>,
    visible: usize,
    targets: Vec<(u32, Item)>,
    pub items: Vec<Item>,
    pub native_focus: u32,
    replace_focus: bool,
    settings: bool,
    display: Option<super::navigation::OutputTab>,
    confirming: bool,
    footer: super::display_footer::Footer,
}

impl Presentation {
    pub fn new() -> Self {
        Self {
            placement: Default::default(),
            fade: Default::default(),
            pool: Vec::new(),
            visible: 0,
            targets: Vec::new(),
            items: Vec::new(),
            native_focus: 0,
            replace_focus: false,
            settings: false,
            display: None,
            confirming: false,
            footer: Default::default(),
        }
    }

    pub fn item(&self, component: u32) -> Option<Item> {
        self.targets
            .iter()
            .find_map(|&(id, item)| (id == component).then_some(item))
    }

    pub fn update(
        &mut self,
        memory: &Memory<'_>,
        guest: &impl Guest,
        binding: Binding,
        nav: &mut Navigation,
        layout: &mut Layout,
        write: &impl Fn(super::Property) -> bool,
    ) -> Option<()> {
        #[cfg(windows)]
        nav.sync_guitars();
        if nav.in_settings()
            && !nav.in_display()
            && !nav.in_audio()
            && nav.tab == super::navigation::Tab::Midi
            && nav.midi.refresh()
        {
            nav.reconcile_midi(&mut state());
        }
        if nav.in_audio() {
            nav.audio.outputs.refresh();
        }
        let rows = {
            let mut input = state();
            if nav.in_audio() {
                let endpoint = nav.audio.endpoint(&input);
                nav.audio.reading = input.microphones.test_reading(endpoint, &nav.audio.draft);
                if endpoint.is_none()
                    && matches!(
                        nav.selected,
                        Some(Item::Device(
                            super::navigation::AudioControl::Test
                                | super::navigation::AudioControl::Volume
                        ))
                    )
                {
                    nav.focus(
                        &mut input,
                        Some(Item::Device(super::navigation::AudioControl::Microphone)),
                    );
                }
            } else {
                input.microphones.stop_test();
            }
            nav.validate_device(&mut input);
            nav.sync_midi_editor(&mut input);
            nav.sync_confirmation(&mut input, std::time::Instant::now());
            nav.sync_panel(input.display.current.show_performance);
            let rows = if binding.game_options {
                GameOption::ALL
                    .into_iter()
                    .map(|option| {
                        let label = match option {
                            _ if input.game_settings.failed == Some(option) => {
                                &input.labels.pc_write_failed
                            }
                            GameOption::SkipIntro => &input.labels.pc_skip_intro,
                            GameOption::GuitarEffects => &input.labels.pc_guitar_effects,
                        };
                        (Item::Game(option), label.to_string())
                    })
                    .collect()
            } else {
                nav.rows(&input)
            };
            if nav
                .selected
                .is_some_and(|id| !rows.iter().any(|(item, _)| *item == id))
            {
                nav.focus(&mut input, Some(Item::Tab(nav.tab)));
            }
            rows
        };
        let labels = state().labels.clone();
        self.footer.update(memory, guest, layout, nav, &labels);
        let display = (nav.in_display() || nav.in_audio()).then_some(nav.output_tab);
        let confirming = nav.review_seconds.is_some();
        if self.display != display
            || self.confirming != confirming
            || (nav.in_audio() && rows.len() != self.items.len())
        {
            self.confirming = confirming;
            // The output page uses right-aligned rows. Keep those font and
            // alignment overrides out of the controls editor and native menu.
            for button in self.pool.drain(..) {
                button.release(guest);
            }
            self.display = display;
        }
        self.settings = nav.in_settings();
        self.native_focus = layout.selected;
        self.replace_focus = matches!(
            nav.selected,
            Some(Item::Controls | Item::Display | Item::Audio | Item::Updates | Item::Game(_))
        );
        // A hotplug or page change can reuse a guest button for a new action.
        // A held pointer must never activate its new occupant.
        if self
            .items
            .iter()
            .copied()
            .ne(rows.iter().map(|(item, _)| *item))
        {
            state().menu.cancel();
            self.items = rows.iter().map(|(item, _)| *item).collect();
        }
        let mut page = {
            let mut input = state();
            nav.scroll(&mut input, &self.items);
            page::compose(&input, nav, rows)
        };
        let extra_rows = if self.settings { 0 } else { page.len() };
        if self.placement.center(binding, guest, write, extra_rows)? {
            // The camera projected these bounds before the native transforms
            // changed. The next poll will see the newly drawn buttons.
            layout.rows.clear();
        }
        let first = binding.height(memory, 0)?;
        let pitch = first - binding.height(memory, 1)?;
        let origin = f32::from_bits(guest.word(binding.last().checked_add(0x90)?)?);
        if self.replace_focus {
            // The original popup retains its own focus and navigation links.
            let source = self.native_focus;
            let text = guest.word(source.checked_add(0x15c)?)?;
            let bytes = memory.read::<128>(text)?;
            let end = bytes.iter().position(|b| *b == 0)?;
            let caption = std::str::from_utf8(&bytes[..end]).ok()?.to_owned();
            let height = f32::from_bits(guest.word(source.checked_add(0x98)?)?);
            page.push(Label::new(
                Role::Caption,
                caption,
                0.,
                (first - height) / pitch,
                false,
            ));
        }
        let directory = memory.read::<0x204>(binding.directory)?;
        let local = word(&directory, 0x200)?;
        let camera = Camera::read(
            memory,
            if local == 0 {
                word(&memory.read::<124>(BAND_UI)?, 0x34)?
            } else {
                local
            },
        )?;
        let camera = camera.with_viewport(state().menu.settings_viewport);
        let mut columns = [None; 2];
        let mut capture = None;
        let alphas = self.fade.sample(
            (self.settings && nav.has_bindings()).then_some(nav.first),
            std::time::Instant::now(),
        );
        let mut row_opacity = alphas.into_iter();
        let mut tabs = [None; crate::settings_art::TAB_COUNT];
        let mut output_tabs = [None; 2];
        let mut pads = Vec::new();
        let mut actions = Vec::new();
        self.targets.clear();
        if self.settings {
            layout.kind = crate::menu::layout::ScreenKind::ControlSettings;
            layout.rows.clear();
        }
        let mut widgets = super::display_page::Widgets::default();
        #[cfg(windows)]
        let mut fret = None;
        let mut midi = crate::settings_art::MidiArt::default();
        let hdr_available = state().display.hdr_available;
        for (index, label) in page.iter().enumerate() {
            if index == self.pool.len() {
                self.pool.push(NativeButton::create(guest, binding.last())?);
                if self.display.is_some() {
                    let button = self.pool.last_mut()?;
                    super::display_page::style(guest, button, &label.role, pitch)?;
                }
            }
            let button = &mut self.pool[index];
            button.read(memory, binding.parent)?;
            let x = origin + pitch * label.x;
            let height = first - pitch * label.row;
            if !height.is_finite() || !x.is_finite() {
                return None;
            }
            button.prepare(guest, &label.text, x, height, label.focused)?;
            let opacity = match label.role {
                Role::Button(item) if item.binding() => row_opacity.next()?,
                _ => 255,
            };
            button.set_opacity(guest, opacity)?;
            if matches!(label.role, Role::Caption | Role::Heading) {
                continue;
            }
            let bytes = button.read(memory, binding.parent)?;
            // Newly placed components have no valid world transform until drawn.
            if bytes[0xe0] != 0 {
                continue;
            }
            let Some(mut target) = camera.target(memory, button.base, &bytes) else {
                continue;
            };
            match label.role {
                #[cfg(windows)]
                Role::Fret(slot) => {
                    fret = Some((slot, crate::settings_art::Trim::at(target.bounds)))
                }
                Role::SectionTitle => {
                    midi.title = Some(crate::settings_art::Trim::at(target.bounds))
                }
                Role::MidiCaption(owner) => {
                    self.targets.push((button.base, owner));
                    layout.rows.push(target);
                }
                Role::Countdown(seconds) => {
                    let track = camera.track(&bytes, [0., pitch])?;
                    widgets.art.countdown = crate::display_art::Countdown::project(
                        seconds,
                        track,
                        target.bounds.center_y(),
                    );
                }
                Role::Button(Item::Device(control)) => {
                    let track = camera.track(&bytes, [0., pitch])?;
                    widgets.project_audio(nav, control, target, track);
                }
                Role::Button(Item::Output(control)) => {
                    let track = camera.track(&bytes, [0., pitch])?;
                    widgets.project(nav, control, target, track, hdr_available);
                }
                Role::Button(item) if item.binding() => actions.push((item, target)),
                Role::Column(i) => columns[i] = Some(target.bounds.center_x()),
                Role::Capture => capture = Some(target.bounds),
                Role::Button(item) => {
                    if let Item::Game(option) = item {
                        let [[anchor, _], [edge, _]] = camera.track(&bytes, [0., pitch])?;
                        let unit = (edge - anchor).abs();
                        widgets.art.checks[option as usize] =
                            Some(super::display_page::trailing_check(
                                &mut target,
                                unit,
                                state().game_settings.enabled(option),
                            ));
                    }
                    if let Item::Midi(control) = item {
                        if control == super::navigation::MidiControl::Assign {
                            midi.assign = Some(crate::settings_art::Trim::at(target.bounds));
                        }
                        let track = camera.track(&bytes, [0., pitch])?;
                        super::midi_arrows::project(
                            &mut midi.arrows,
                            &mut widgets.targets,
                            item,
                            target,
                            nav.selected == Some(item),
                            track[1][0] - track[0][0],
                        );
                    }
                    self.targets.push((button.base, item));
                    if nav.selected == Some(item) {
                        layout.selected = button.base;
                    }
                    if let Item::Tab(tab) = item {
                        tabs[tab as usize] = Some(target);
                    } else if let Item::OutputTab(tab) = item {
                        output_tabs[tab as usize] = Some(target);
                    } else if let Item::Gamepad(port) = item {
                        pads.push((port, target));
                    } else {
                        layout.rows.push(target);
                    }
                }
                Role::Caption | Role::Heading => {}
            }
        }
        self.visible = page.len();
        for (target, item) in widgets.targets {
            if nav.selected == Some(item)
                && nav
                    .arrow
                    .map_or(!super::display_page::is_part(target.id), |id| {
                        id == target.id
                    })
            {
                layout.selected = target.id;
            }
            if self.targets.iter().all(|(id, _)| *id != target.id) {
                self.targets.push((target.id, item));
            }
            layout.rows.push(target);
        }
        widgets.art.tabs =
            super::tabs::project_output(nav, output_tabs.each_mut().map(Option::as_mut));
        layout.rows.extend(output_tabs.into_iter().flatten());
        let mut strip = super::tabs::project(nav, tabs.each_mut().map(Option::as_mut));
        if let Some(strip) = &mut strip
            && pads.len()
                == self
                    .items
                    .iter()
                    .filter(|item| matches!(item, Item::Gamepad(_)))
                    .count()
        {
            strip.controllers = super::tabs::project_controllers(nav, *strip, &mut pads);
            layout
                .rows
                .extend(pads.into_iter().map(|(_, target)| target));
        }
        layout.rows.extend(tabs.into_iter().flatten());
        let mut input = state();
        input.display_art = (self.display.is_some() || binding.game_options).then_some(widgets.art);
        input.settings_art = strip.map(|tabs| crate::settings_art::SettingsArt {
            tabs,
            #[cfg(windows)]
            fret,
            midi,
            grid: cells::project(&input, nav, layout, columns, &actions, alphas, capture),
        });
        self.targets.extend(
            layout
                .rows
                .iter()
                .filter_map(|row| cells::decode(row.id).map(|(item, _)| (row.id, item))),
        );
        Some(())
    }

    pub fn draw(&self, binding: Binding, component: u32, guest: &impl Guest) -> bool {
        if !binding.contains(component) || guest.word(component + 0x214) != Some(binding.directory)
        {
            return false;
        }
        if component == binding.last() {
            for button in self.pool.iter().take(self.visible) {
                if !button.draw(guest) {
                    return false;
                }
            }
        }
        self.settings || (self.replace_focus && component == self.native_focus)
    }

    pub fn release(
        self,
        guest: &impl Guest,
        binding: Binding,
        write: &impl Fn(super::Property) -> bool,
    ) {
        self.placement.restore(binding, guest, write);
        for button in self.pool {
            button.release(guest);
        }
    }
}
