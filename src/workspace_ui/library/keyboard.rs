//! Keyboard navigation follows the exact tree rendered on the previous frame.
//! Only lightweight row IDs are retained, never a copy of the media catalog.
use super::*;
use egui::{Id, Key, Modifiers};

pub(super) fn search() -> Id {
    Id::new("library-search")
}
pub(super) fn locations() -> Id {
    Id::new("library-locations")
}
pub(super) fn results() -> Id {
    Id::new("library-results")
}

#[derive(Clone, Copy)]
struct Entry {
    id: Id,
    parent: Option<Id>,
    expanded: Option<bool>,
}

#[derive(Default)]
pub(crate) struct Cursor {
    entries: Vec<Entry>,
    selected: Option<Id>,
    scroll: bool,
    command: Option<Key>,
}

impl Cursor {
    pub(crate) fn begin(&mut self) {
        self.entries.clear();
    }

    pub(crate) fn finish(&mut self, ctx: &egui::Context) {
        self.command = None;
        if ctx.memory(|m| m.has_focus(results()))
            && !self.entries.iter().any(|r| Some(r.id) == self.selected)
        {
            self.selected = self.entries.first().map(|r| r.id);
            self.scroll = true;
        }
    }

    pub(super) fn register(
        &mut self,
        r: &egui::Response,
        parent: Option<Id>,
        expanded: Option<bool>,
    ) -> bool {
        self.entries.push(Entry {
            id: r.id,
            parent,
            expanded,
        });
        if r.clicked() || r.secondary_clicked() {
            self.selected = Some(r.id);
            r.ctx.memory_mut(|m| m.request_focus(results()));
        }
        if self.selected.is_none() && r.ctx.memory(|m| m.has_focus(results())) {
            self.selected = Some(r.id);
        }
        let active = self.selected == Some(r.id);
        if active && std::mem::take(&mut self.scroll) {
            r.scroll_to_me(None);
        }
        active
    }

    // A row can toggle after registration, before its children are drawn.
    pub(super) fn set_expanded(&mut self, r: &egui::Response, expanded: bool) {
        if let Some(entry) = self.entries.last_mut().filter(|e| e.id == r.id) {
            entry.expanded = Some(expanded);
        }
    }

    pub(crate) fn palette(&mut self, r: &egui::Response) -> bool {
        if self.register(r, None, None) && r.ctx.memory(|m| m.has_focus(results())) {
            r.ctx
                .layer_painter(r.layer_id)
                .with_clip_rect(r.interact_rect)
                .rect_stroke(
                    r.rect,
                    3.,
                    Stroke::new(
                        1.,
                        r.ctx.style_of(r.ctx.theme()).visuals.selection.stroke.color,
                    ),
                    egui::StrokeKind::Inside,
                );
            return self.enter(r);
        }
        false
    }

    pub(super) fn key(&self, r: &egui::Response) -> Option<Key> {
        self.command.filter(|_| self.selected == Some(r.id))
    }

    pub(super) fn enter(&self, r: &egui::Response) -> bool {
        self.key(r) == Some(Key::Enter)
    }

    fn navigate(&mut self, ctx: &egui::Context, key: Key) {
        let Some(index) = self
            .entries
            .iter()
            .position(|r| Some(r.id) == self.selected)
        else {
            ctx.memory_mut(|m| m.request_focus(locations()));
            return;
        };
        let row = self.entries[index];
        let last = self.entries.len() - 1;
        self.selected = match key {
            Key::Home => Some(self.entries[0].id),
            Key::End => Some(self.entries[last].id),
            Key::ArrowUp => Some(self.entries[index.saturating_sub(1)].id),
            Key::ArrowDown => Some(self.entries[(index + 1).min(last)].id),
            Key::ArrowLeft if row.expanded != Some(true) => {
                if row.parent.is_none() {
                    ctx.memory_mut(|m| m.request_focus(locations()));
                }
                row.parent.or(self.selected)
            }
            Key::ArrowRight if row.expanded == Some(true) => self
                .entries
                .get(index + 1)
                .filter(|r| r.parent == Some(row.id))
                .map(|r| r.id)
                .or(self.selected),
            _ => {
                self.command = Some(key);
                self.selected
            }
        };
        self.scroll = true;
    }
}

impl Manager {
    pub fn toggle_library(&mut self, ctx: &egui::Context) {
        self.library_open = !self.library_open;
        if self.library_open {
            self.browser.focus_locations = true;
            ctx.memory_mut(|m| m.request_focus(locations()));
        }
    }

    pub(in crate::workspace_ui) fn change_location(&mut self, tab: BrowserTab) {
        self.browser_tab = tab;
        self.browser.query.clear();
        self.browser.cursor = Cursor::default();
        self.browser.reveal = None;
    }

    pub fn browser_shortcut(&mut self, ctx: &egui::Context, storage: &Storage) -> bool {
        if !self.library_open {
            return false;
        }
        // egui clears focus at the start of Escape. Recover the previous
        // owner only for this event, never for destructive actions.
        let Some(focus) = ctx.memory(|m| m.focused()).or_else(|| {
            if !ctx.input(|i| i.key_pressed(Key::Escape)) {
                return None;
            }
            ctx.memory(|m| {
                [locations(), results(), search()]
                    .into_iter()
                    .find(|&id| m.had_focus_last_frame(id))
            })
        }) else {
            return false;
        };
        if ![locations(), results(), search()].contains(&focus) {
            return false;
        }
        let event = ctx.input(|input| {
            if !input.focused {
                return None;
            }
            input.events.iter().find_map(|event| {
                let egui::Event::Key {
                    key,
                    pressed: true,
                    repeat,
                    modifiers,
                    ..
                } = *event
                else {
                    return None;
                };
                let arrow = matches!(
                    key,
                    Key::ArrowUp | Key::ArrowDown | Key::ArrowLeft | Key::ArrowRight
                );
                if focus == search() {
                    return (!modifiers.any()
                        && matches!(
                            key,
                            Key::ArrowDown | Key::ArrowUp | Key::Enter | Key::Escape
                        ))
                    .then_some((key, modifiers, repeat && !arrow));
                }
                let rename = key == Key::R
                    && modifiers.matches_logically(Modifiers::COMMAND)
                    && !modifiers.shift
                    && !modifiers.alt;
                let plain = !modifiers.any()
                    && (arrow
                        || matches!(
                            key,
                            Key::Enter
                                | Key::Escape
                                | Key::Home
                                | Key::End
                                | Key::Delete
                                | Key::Backspace
                                | Key::F2
                                | Key::Num1
                                | Key::Num2
                                | Key::Num3
                                | Key::Num4
                                | Key::Num5
                                | Key::Num6
                                | Key::Num7
                        ));
                (plain || rename).then_some((key, modifiers, repeat && !arrow))
            })
        });
        let Some((key, mods, ignore)) = event else {
            return false;
        };
        ctx.input_mut(|input| input.consume_key(mods, key));
        ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
        if ignore {
            return true;
        }
        if focus == search() {
            if key == Key::Escape && !self.browser.query.is_empty() {
                self.browser.query.clear();
                self.browser.cursor = Cursor::default();
                self.browser.focus_search = true;
            } else {
                let target = if matches!(key, Key::ArrowDown | Key::Enter) {
                    results()
                } else {
                    locations()
                };
                ctx.memory_mut(|m| m.request_focus(target));
                self.browser.cursor.scroll = true;
            }
        } else if focus == locations() {
            let tabs: Vec<_> = (0..7)
                .filter(|i| storage.browser.removed & (1 << i) == 0)
                .map(Collection)
                .chain(SECTIONS.map(|(tab, _)| tab))
                .collect();
            let i = tabs
                .iter()
                .position(|&t| t == self.browser_tab)
                .unwrap_or(0);
            match key {
                Key::ArrowUp if i == 0 => self.browser.focus_search = true,
                Key::ArrowUp => self.change_location(tabs[i - 1]),
                Key::ArrowDown => self.change_location(tabs[(i + 1).min(tabs.len() - 1)]),
                Key::Home => self.change_location(tabs[0]),
                Key::End => self.change_location(*tabs.last().unwrap()),
                Key::ArrowRight | Key::Enter => {
                    ctx.memory_mut(|m| m.request_focus(results()));
                    self.browser.cursor.scroll = true;
                }
                Key::ArrowLeft => self.browser.focus_search = true,
                Key::Escape => ctx.memory_mut(|m| m.surrender_focus(focus)),
                _ => {
                    if let Collection(i) = self.browser_tab {
                        match key {
                            Key::F2 | Key::R => {
                                self.browser.rename = Some((i, name(storage, i).into(), true))
                            }
                            Key::Delete | Key::Backspace => self.delete_collection = Some(i),
                            _ => {}
                        }
                    }
                }
            }
            self.browser.scroll_location = true;
        } else if key == Key::Escape {
            ctx.memory_mut(|m| m.request_focus(locations()));
            self.browser.scroll_location = true;
        } else {
            self.browser.cursor.navigate(ctx, key);
            self.browser.scroll_location = ctx.memory(|m| m.has_focus(locations()));
        }
        true
    }
}
