//! Local project launcher and recent-document index. The portable project owns
//! its assets and creative data; this index only stores browsing metadata.
use super::*;
use crate::project::{Project, Replacement, Template};
use crate::scenes::library::Preview;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

const LIMIT: usize = 32;
const INDEX: &str = "projects.json";
const MAX_INDEX_BYTES: u64 = 16 * 1024 * 1024;

#[derive(Clone, Serialize, Deserialize)]
struct Recent {
    path: PathBuf,
    opened: u64,
    #[serde(default)]
    scene_count: Option<usize>,
    #[serde(default)]
    scene_name: Option<String>,
    #[serde(default)]
    preview: Option<Preview>,
}
impl Recent {
    fn title(&self) -> String {
        project_title(&self.path)
    }
}
pub(super) fn project_title(path: &Path) -> String {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    name.strip_suffix(".symphos.json")
        .or_else(|| name.strip_suffix(".json"))
        .unwrap_or(&name)
        .into()
}
fn time_seconds(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn identity(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_owned())
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Index {
    entries: Vec<Recent>,
    hidden: Vec<PathBuf>,
    onboarding_pending: bool,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Tab {
    #[default]
    Recent,
    Templates,
}

struct LibraryListing {
    frame: u64,
    rows: Vec<(String, PathBuf)>,
}
#[derive(Default)]
pub(super) struct Browser {
    pub open: bool,
    pub first_launch: bool,
    pub audio_requested: bool,
    index: Index,
    migrate: bool,
    recent_menu: Vec<crate::project_menu::RecentProject>,
    library: Option<LibraryListing>,
    last_refresh: Option<Instant>,
    tab: Tab,
    query: String,
    available: HashMap<PathBuf, (bool, bool)>,
    textures: HashMap<PathBuf, egui::TextureHandle>,
    capture: Option<Capture>,
    notice: Option<String>,
}
struct Capture {
    path: PathBuf,
    rect: Rect,
    scale: f32,
    started: Instant,
}
#[derive(Debug, PartialEq, Eq)]
enum Action {
    Continue,
    Browse,
    Replace(Replacement),
    Forget(PathBuf),
    Reveal(PathBuf),
    Refresh,
}

impl Browser {
    pub(super) fn load(dir: &Path, recovered: bool) -> Self {
        let index_path = dir.join(INDEX);
        let mut notice = None;
        let mut index: Index = if index_path.exists() {
            match std::fs::metadata(&index_path)
                .ok()
                .filter(|m| m.len() <= MAX_INDEX_BYTES)
                .and_then(|_| std::fs::read(&index_path).ok())
                .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            {
                Some(index) => index,
                None => {
                    let rejected = dir.join("projects.rejected.json");
                    if !rejected.exists() {
                        let _ = std::fs::copy(&index_path, &rejected);
                    }
                    notice = Some("The recent-project index could not be read. Your project files are available through Open project.".into());
                    Index::default()
                }
            }
        } else {
            Index::default()
        };
        index.entries.truncate(LIMIT);
        index.hidden.truncate(LIMIT * 4);
        index
            .entries
            .retain(|entry| !entry.path.as_os_str().is_empty() && entry.path.is_absolute());
        for entry in &mut index.entries {
            if entry
                .preview
                .as_ref()
                .is_some_and(|preview| !preview.valid())
            {
                entry.preview = None;
            }
        }
        let first_launch =
            index.onboarding_pending || (!recovered && (!index_path.exists() || notice.is_some()));
        index.onboarding_pending = first_launch;
        let mut browser = Self {
            open: first_launch,
            first_launch,
            tab: if first_launch {
                Tab::Templates
            } else {
                Tab::Recent
            },
            index,
            migrate: !index_path.exists(),
            notice,
            ..Default::default()
        };
        if browser.migrate
            && let Ok(path) = std::fs::read_to_string(dir.join("recent-project.txt"))
        {
            let path = identity(Path::new(path.trim()));
            if path.is_absolute()
                && !browser.index.hidden.contains(&path)
                && !browser.index.entries.iter().any(|entry| entry.path == path)
            {
                browser.index.entries.push(Recent {
                    path,
                    opened: 0,
                    scene_count: None,
                    scene_name: None,
                    preview: None,
                });
                browser.index.entries.truncate(LIMIT);
            }
        }
        if browser.migrate {
            browser.discover(dir);
        }
        browser.refresh();
        browser.persist(dir);
        browser
    }
    fn persist(&mut self, dir: &Path) {
        let result = serde_json::to_vec(&self.index)
            .map_err(std::io::Error::other)
            .and_then(|bytes| crate::workspace::atomic_write(&dir.join(INDEX), &bytes));
        if let Err(error) = result {
            self.notice = Some(format!("Could not update recent projects: {error}"));
        }
    }
    pub(super) fn remember(&mut self, dir: &Path, path: &Path, project: &Project) {
        self.library = None;
        let path = identity(path);
        self.index.hidden.retain(|hidden| hidden != &path);
        let index = self
            .index
            .entries
            .iter()
            .position(|entry| entry.path == path);
        let previous = index.map(|i| self.index.entries.remove(i));
        let current = project.scenes.current();
        let preview = previous
            .and_then(|entry| entry.preview)
            .or_else(|| current.and_then(|scene| scene.preview.clone()));
        self.textures.remove(&path);
        self.index.entries.insert(
            0,
            Recent {
                path: path.clone(),
                opened: time_seconds(SystemTime::now()),
                scene_count: Some(project.scenes.scenes.len()),
                scene_name: current.map(|scene| scene.name.clone()),
                preview,
            },
        );
        self.index.entries.truncate(LIMIT);
        self.textures
            .retain(|key, _| self.index.entries.iter().any(|entry| &entry.path == key));
        self.available
            .retain(|key, _| self.index.entries.iter().any(|entry| &entry.path == key));
        self.available.insert(
            path.clone(),
            (path.is_file(), Project::backup_path(&path).is_file()),
        );
        self.update_recent_menu();
        self.persist(dir);
    }
    pub(super) fn remember_restored(&mut self, dir: &Path, path: &Path, project: &Project) {
        if self.migrate || self.index.entries.iter().any(|entry| entry.path == path) {
            self.remember(dir, path, project);
        }
    }
    pub(super) fn recent_menu(&self) -> &[crate::project_menu::RecentProject] {
        &self.recent_menu
    }
    pub(super) fn recent_path(&self, index: usize) -> Option<PathBuf> {
        self.index
            .entries
            .get(index)
            .map(|entry| entry.path.clone())
    }
    fn update_recent_menu(&mut self) {
        self.recent_menu = self
            .index
            .entries
            .iter()
            .take(crate::project_menu::RECENT_LIMIT)
            .map(|entry| {
                let (available, recoverable) =
                    self.available.get(&entry.path).copied().unwrap_or_default();
                let title = entry.title();
                let repeated = self
                    .index
                    .entries
                    .iter()
                    .filter(|other| other.title() == title)
                    .count()
                    > 1;
                let title = if repeated {
                    format!(
                        "{} — {}",
                        title,
                        entry.path.parent().unwrap_or(&entry.path).display()
                    )
                } else {
                    title
                };
                crate::project_menu::RecentProject {
                    title: if available {
                        title
                    } else {
                        format!("{title} (missing)")
                    },
                    available,
                    recoverable,
                }
            })
            .collect();
    }
    pub(super) fn clear_recent(&mut self, dir: &Path) {
        self.library = None;
        self.index.entries.clear();
        self.available.clear();
        self.textures.clear();
        self.recent_menu.clear();
        self.persist(dir);
    }
    fn forget(&mut self, dir: &Path, path: &Path) {
        self.library = None;
        self.index.entries.retain(|entry| entry.path != path);
        self.index.hidden.retain(|hidden| hidden != path);
        self.index.hidden.insert(0, path.to_owned());
        self.index.hidden.truncate(LIMIT * 4);
        self.textures.remove(path);
        self.available.remove(path);
        self.update_recent_menu();
        self.persist(dir);
    }
    pub(super) fn finish(&mut self, dir: &Path) {
        if self.first_launch {
            self.index.onboarding_pending = false;
            self.first_launch = false;
            self.persist(dir);
        }
        self.open = false;
    }
    fn library_paths(dir: &Path, limit: usize) -> Vec<PathBuf> {
        let mut paths = Vec::new();
        if let Ok(entries) = std::fs::read_dir(dir.join("Projects")) {
            for entry in entries.filter_map(Result::ok).take(limit) {
                let path = entry.path();
                let Ok(kind) = entry.file_type() else {
                    continue;
                };
                if !kind.is_dir()
                    && !path
                        .file_name()
                        .is_some_and(|name| name.to_string_lossy().ends_with(".symphos.json"))
                {
                    continue;
                }
                let Ok(path) = Project::resolve_open_path(&path) else {
                    continue;
                };
                if !path.is_file() {
                    continue;
                }
                let path = identity(&path);
                paths.push(path);
            }
        }
        paths
    }
    pub(super) fn project_rows(
        &mut self,
        dir: &Path,
        frame: u64,
        refresh: bool,
    ) -> &[(String, PathBuf)] {
        if refresh
            || self
                .library
                .as_ref()
                .is_none_or(|list| list.frame + 1 < frame)
        {
            self.library = Some(LibraryListing {
                frame,
                rows: self.library_projects(dir),
            });
        }
        let listing = self.library.as_mut().unwrap();
        listing.frame = frame;
        &listing.rows
    }
    fn library_projects(&self, dir: &Path) -> Vec<(String, PathBuf)> {
        let mut paths = Self::library_paths(dir, usize::MAX);
        paths.extend(
            self.index
                .entries
                .iter()
                .filter(|e| e.path.is_file())
                .map(|e| e.path.clone()),
        );
        paths.sort();
        paths.dedup();
        let mut projects: Vec<_> = paths.into_iter().map(|p| (project_title(&p), p)).collect();
        projects.sort_by_cached_key(|(name, _)| name.to_lowercase());
        projects
    }
    fn discover(&mut self, dir: &Path) {
        // Only scan the app's default Projects directory, one level deep. All
        // other locations are added through successful Open and Save actions.
        let mut discovered = Vec::new();
        for path in Self::library_paths(dir, 256) {
            if self.index.hidden.contains(&path)
                || self.index.entries.iter().any(|entry| entry.path == path)
                || discovered.iter().any(|entry: &Recent| entry.path == path)
            {
                continue;
            }
            let opened = std::fs::metadata(&path)
                .and_then(|m| m.modified())
                .map(time_seconds)
                .unwrap_or(0);
            discovered.push(Recent {
                path,
                opened,
                scene_count: None,
                scene_name: None,
                preview: None,
            });
        }
        discovered.sort_by_key(|entry| std::cmp::Reverse(entry.opened));
        self.index.entries.extend(
            discovered
                .into_iter()
                .take(LIMIT.saturating_sub(self.index.entries.len())),
        );
    }
    pub(super) fn refresh(&mut self) {
        self.last_refresh = Some(Instant::now());
        self.available = self
            .index
            .entries
            .iter()
            .map(|entry| {
                (
                    entry.path.clone(),
                    (
                        entry.path.is_file(),
                        Project::backup_path(&entry.path).is_file(),
                    ),
                )
            })
            .collect();
        self.textures
            .retain(|key, _| self.index.entries.iter().any(|entry| &entry.path == key));
        self.update_recent_menu();
    }
    pub(super) fn refresh_if_due(&mut self) {
        if self
            .last_refresh
            .is_none_or(|last| last.elapsed() >= Duration::from_secs(5))
        {
            self.refresh();
        }
    }
    pub(super) fn show_now(&mut self, templates: bool) {
        self.refresh();
        self.open = true;
        self.query.clear();
        self.tab = if templates || self.first_launch {
            Tab::Templates
        } else {
            Tab::Recent
        };
    }
    pub(super) fn request_preview(&mut self, ctx: &egui::Context, path: &Path, rect: Rect) {
        if self.open || !rect.is_positive() || self.capture.is_some() {
            return;
        }
        let started = Instant::now();
        self.capture = Some(Capture {
            path: identity(path),
            rect,
            scale: ctx.pixels_per_point(),
            started,
        });
        // Give the request its own token so it does not interfere with the
        // scene library's existing capture workflow.
        ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::new((
            "project-thumbnail",
            started,
        ))));
    }
    pub(super) fn receive_preview(&mut self, ctx: &egui::Context, dir: &Path) {
        let Some(capture) = &self.capture else {
            return;
        };
        let image = ctx.input(|i| {
            i.events.iter().find_map(|event| {
                if let egui::Event::Screenshot {
                    image, user_data, ..
                } = event
                    && user_data
                        .data
                        .as_ref()
                        .and_then(|data| data.downcast_ref::<(&str, Instant)>())
                        == Some(&("project-thumbnail", capture.started))
                {
                    Some(image.clone())
                } else {
                    None
                }
            })
        });
        if image.is_none() && capture.started.elapsed() < Duration::from_secs(3) {
            return;
        }
        let capture = self.capture.take().unwrap();
        if let Some(preview) =
            image.and_then(|image| Preview::capture(&image, capture.rect, capture.scale))
            && let Some(entry) = self
                .index
                .entries
                .iter_mut()
                .find(|entry| entry.path == capture.path)
        {
            entry.preview = Some(preview);
            self.textures.remove(&capture.path);
            self.persist(dir);
        }
    }

    fn show(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        theme: &AppTheme,
        current: Option<&Path>,
        recovered: bool,
        mut audio_setup: impl FnMut(&mut egui::Ui, &mut bool),
    ) -> Option<Action> {
        let mut action = None;
        let mut page = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("project-browser-page")
                .layout(Layout::top_down(Align::Min))
                .max_rect(rect.shrink(20.0)),
        );
        page.set_clip_rect(rect);
        workspace_ui::inspector_controls_style(&mut page, theme);
        page.spacing_mut().interact_size.y = 30.0;
        page.spacing_mut().item_spacing = Vec2::new(9.0, 7.0);
        page.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(if self.first_launch {
                    "Welcome to Symphos"
                } else {
                    "Projects"
                })
                .size(24.0)
                .strong(),
            );
            let mut back = |ui: &mut egui::Ui| {
                if ui
                    .button(if self.first_launch {
                        "Continue to workspace"
                    } else {
                        "Back to workspace"
                    })
                    .clicked()
                {
                    action = Some(Action::Continue);
                }
            };
            if ui.available_width() >= 180.0 {
                ui.with_layout(Layout::right_to_left(Align::Center), back);
            } else {
                back(ui);
            }
        });
        page.horizontal_wrapped(|ui| {
            if ui.button("Open project…").clicked() {
                action = Some(Action::Browse);
            }
            if ui.button("New empty project").clicked() {
                action = Some(Action::Replace(Replacement::New(Template::Empty)));
            }
            if ui.button("Refresh").clicked() {
                action = Some(Action::Refresh);
            }
        });
        if let Some(notice) = &self.notice {
            page.colored_label(theme.warning, notice);
        }
        if self.first_launch {
            egui::Frame::new()
                .fill(theme.panel)
                .stroke(Stroke::new(1.0, theme.card))
                .corner_radius(6.0)
                .inner_margin(12)
                .show(&mut page, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new("Connect your audio").size(16.0).strong());
                    #[cfg(target_os = "macos")]
                    ui.label("Play audio on your Mac to drive live visuals. Audio interfaces can be connected later in Signals.");
                    #[cfg(not(target_os = "macos"))]
                    ui.label("Choose system audio or an input device to drive live visuals.");
                    audio_setup(ui, &mut self.audio_requested);
                });
        } else {
            egui::Frame::new()
                .fill(theme.panel)
                .corner_radius(5.0)
                .inner_margin(10)
                .show(&mut page, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        let title =
                            current.map_or_else(|| "Untitled project".into(), project_title);
                        ui.strong(title);
                        if recovered {
                            ui.weak("Restored session");
                        }
                        if ui.button("Continue editing").clicked() {
                            action = Some(Action::Continue);
                        }
                    });
                });
        }
        page.add_space(6.0);
        page.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.tab, Tab::Recent, "Recent projects");
            ui.selectable_value(&mut self.tab, Tab::Templates, "Starter scenes");
            ui.add(
                egui::TextEdit::singleline(&mut self.query)
                    .hint_text("Search…")
                    .desired_width(180.0),
            );
        });
        page.separator();
        egui::ScrollArea::vertical()
            .id_salt("project-browser-scroll")
            .auto_shrink([false, false])
            .show(&mut page, |ui| {
                let query = self.query.trim().to_lowercase();
                match self.tab {
                    Tab::Recent => {
                        let entries: Vec<_> = self
                            .index
                            .entries
                            .iter()
                            .filter(|entry| {
                                entry.title().to_lowercase().contains(&query)
                                    || entry.path.to_string_lossy().to_lowercase().contains(&query)
                                    || entry
                                        .scene_name
                                        .as_ref()
                                        .is_some_and(|name| name.to_lowercase().contains(&query))
                            })
                            .cloned()
                            .collect();
                        if entries.is_empty() {
                            ui.weak(if query.is_empty() {
                                "Open a project or choose a starter scene to begin."
                            } else {
                                "No projects match your search."
                            });
                        }
                        grid(ui, &entries, |ui, entry| {
                            let (exists, backup) =
                                self.available.get(&entry.path).copied().unwrap_or_default();
                            let mut texture = None;
                            if let Some(preview) = &entry.preview {
                                texture = Some(
                                    self.textures
                                        .entry(entry.path.clone())
                                        .or_insert_with(|| {
                                            ui.ctx().load_texture(
                                                format!("project:{}", entry.path.display()),
                                                preview.image(),
                                                egui::TextureOptions::LINEAR,
                                            )
                                        })
                                        .id(),
                                );
                            }
                            let subtitle = entry.scene_count.map_or_else(
                                || "Symphos project".into(),
                                |n| format!("{n} {}", if n == 1 { "scene" } else { "scenes" }),
                            );
                            let subtitle = entry.scene_name.as_ref().map_or_else(
                                || subtitle.clone(),
                                |name| format!("{name} · {subtitle}"),
                            );
                            let active = current.is_some_and(|path| path == entry.path);
                            let age = time_seconds(SystemTime::now()).saturating_sub(entry.opened)
                                / 86400;
                            let status = if !exists {
                                "File missing".into()
                            } else if active {
                                "Current project".into()
                            } else if entry.opened == 0 {
                                "Ready to open".into()
                            } else if age == 0 {
                                "Today".into()
                            } else if age == 1 {
                                "Yesterday".into()
                            } else {
                                format!("{age} days ago")
                            };
                            let card = card(
                                ui,
                                theme,
                                texture,
                                Icon::Folder,
                                &entry.title(),
                                &subtitle,
                                &status,
                                |ui| {
                                    if ui.add_enabled(exists, egui::Button::new("Open")).clicked() {
                                        action = Some(Action::Replace(Replacement::Open(
                                            entry.path.clone(),
                                        )));
                                    }
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        crate::dropdown::menu_button(ui, "···", |ui| {
                                            if ui
                                                .add_enabled(
                                                    backup,
                                                    egui::Button::new("Open previous save"),
                                                )
                                                .clicked()
                                            {
                                                action = Some(Action::Replace(
                                                    Replacement::Previous(entry.path.clone()),
                                                ));
                                                ui.close();
                                            }
                                            if ui
                                                .add_enabled(
                                                    exists,
                                                    egui::Button::new("Show in folder"),
                                                )
                                                .clicked()
                                            {
                                                action = Some(Action::Reveal(entry.path.clone()));
                                                ui.close();
                                            }
                                            if ui.button("Remove from recents").clicked() {
                                                action = Some(Action::Forget(entry.path.clone()));
                                                ui.close();
                                            }
                                        });
                                    });
                                },
                            );
                            if card.double_clicked() && exists {
                                action =
                                    Some(Action::Replace(Replacement::Open(entry.path.clone())));
                            }
                            card.on_hover_text(entry.path.display().to_string());
                        });
                    }
                    Tab::Templates => {
                        let packs = crate::scenes::packs::all();
                        let mut choices = vec![Template::Analyzer];
                        choices.extend(
                            packs
                                .iter()
                                .enumerate()
                                .filter(|(_, pack)| {
                                    crate::visualizer_catalog::season::creatable(
                                        pack.state.panes[0].kind,
                                    )
                                })
                                .map(|(i, _)| Template::Factory(i)),
                        );
                        choices.retain(|choice| match choice {
                            Template::Analyzer => {
                                "audio analyzer spectrum waveform spectrogram oscilloscope"
                                    .contains(&query)
                            }
                            Template::Factory(i) => format!(
                                "{} {} {}",
                                packs[*i].name, packs[*i].collection, packs[*i].description
                            )
                            .to_lowercase()
                            .contains(&query),
                            Template::Empty => false,
                        });
                        if choices.is_empty() {
                            ui.weak("No starter scenes match your search.");
                        }
                        grid(ui, &choices, |ui, choice| {
                            let (image, icon, title, subtitle, description) = match choice {
                                Template::Analyzer => (
                                    None,
                                    Icon::Bars,
                                    "Audio analyzer",
                                    "Spectrum · waveform · spectrogram",
                                    "A four-pane instrument workspace ready for live audio.",
                                ),
                                Template::Factory(i) => {
                                    let pack = &packs[*i];
                                    (
                                        Some(crate::scenes::packs::thumbnail(ui, *i).id()),
                                        pack.state.panes[0].kind.icon(),
                                        pack.name,
                                        pack.state.panes[0].kind.label(),
                                        pack.description,
                                    )
                                }
                                Template::Empty => return,
                            };
                            let response =
                                card(ui, theme, image, icon, title, subtitle, "", |ui| {
                                    if ui.button("Use template").clicked() {
                                        action = Some(Action::Replace(Replacement::New(*choice)));
                                    }
                                });
                            if response.double_clicked() {
                                action = Some(Action::Replace(Replacement::New(*choice)));
                            }
                            response.on_hover_text(description);
                        });
                    }
                }
            });
        if action.is_none()
            && !egui::Popup::is_any_open(ui.ctx())
            && ui.ctx().memory(|memory| memory.top_modal_layer().is_none())
            && !crate::shortcuts::editing_text(ui.ctx())
            && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            action = Some(Action::Continue);
        }
        action
    }
}

fn grid<T>(ui: &mut egui::Ui, entries: &[T], mut draw: impl FnMut(&mut egui::Ui, &T)) {
    let spacing = 12.0;
    let columns = (((ui.available_width() + spacing) / 235.0).floor() as usize).clamp(1, 5);
    let width = ((ui.available_width() - spacing * (columns - 1) as f32) / columns as f32)
        .clamp(1.0, 320.0);
    for (index, row) in entries.chunks(columns).enumerate() {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = spacing;
            for (column, entry) in row.iter().enumerate() {
                ui.push_id((index, column), |ui| {
                    ui.allocate_ui_with_layout(
                        Vec2::new(width, 0.0),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.set_width(width);
                            draw(ui, entry);
                        },
                    );
                });
            }
        });
        ui.add_space(6.0);
    }
}

#[allow(clippy::too_many_arguments)]
fn card(
    ui: &mut egui::Ui,
    theme: &AppTheme,
    image: Option<egui::TextureId>,
    icon: Icon,
    title: &str,
    subtitle: &str,
    status: &str,
    buttons: impl FnOnce(&mut egui::Ui),
) -> egui::Response {
    let width = ui.available_width();
    egui::Frame::new()
        .fill(theme.panel)
        .stroke(Stroke::new(1.0, theme.card))
        .corner_radius(5)
        .inner_margin(8)
        .show(ui, |ui| {
            ui.set_width((width - 18.0).max(1.0));
            let size = Vec2::new(ui.available_width(), ui.available_width() * 9.0 / 16.0);
            let (rect, response) = ui.allocate_exact_size(size, Sense::click());
            ui.painter().rect_filled(rect, 3.0, theme.navigation);
            if let Some(image) = image {
                crate::output::paint(ui, image, rect);
            } else {
                icons::paint(
                    ui,
                    Rect::from_center_size(rect.center(), Vec2::splat(32.0)),
                    icon,
                    theme.muted,
                );
            }
            ui.add(egui::Label::new(RichText::new(title).size(14.0).strong()).truncate());
            ui.add(egui::Label::new(RichText::new(subtitle).weak()).truncate());
            if !status.is_empty() {
                ui.add(egui::Label::new(RichText::new(status).weak().size(11.0)).truncate());
            }
            ui.horizontal(buttons);
            response
        })
        .inner
}

impl SymphosApp {
    pub(super) fn open_project_browser(&mut self, templates: bool) {
        self.project_browser.show_now(templates);
    }
    pub(super) fn project_browser_view(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        frame: &AnalysisFrame,
    ) {
        let mut browser = std::mem::take(&mut self.project_browser);
        let theme = self.theme.clone();
        let current = self.project_dialog.current_path.clone();
        let action = browser.show(
            ui,
            rect,
            &theme,
            current.as_deref(),
            self.recovered_workspace,
            |ui, requested| self.welcome_audio(ui, frame, requested),
        );
        self.project_browser = browser;
        match action {
            Some(Action::Continue) => self.finish_project_browser(),
            Some(Action::Browse) => {
                self.project_action(ui.ctx(), crate::project_menu::Action::Open)
            }
            Some(Action::Replace(replacement)) => {
                self.request_project_replacement(ui.ctx(), replacement)
            }
            Some(Action::Forget(path)) => self.project_browser.forget(&self.storage.dir, &path),
            Some(Action::Refresh) => {
                self.project_browser.refresh();
                self.project_browser.persist(&self.storage.dir);
            }
            Some(Action::Reveal(path)) => {
                #[cfg(target_os = "macos")]
                let result = std::process::Command::new("/usr/bin/open")
                    .arg("-R")
                    .arg(&path)
                    .spawn();
                #[cfg(not(target_os = "macos"))]
                let result = std::process::Command::new("xdg-open")
                    .arg(path.parent().unwrap_or(&path))
                    .spawn();
                if let Err(error) = result {
                    self.project_browser.notice = Some(error.to_string());
                }
            }
            None => {}
        }
    }
    pub(super) fn finish_project_browser(&mut self) {
        let first = self.project_browser.first_launch;
        self.project_browser.finish(&self.storage.dir);
        if first && !self.project_browser.audio_requested && self.selected_node.is_none() {
            self.engine.refresh_sources();
        }
    }
    fn welcome_audio(&mut self, ui: &mut egui::Ui, frame: &AnalysisFrame, requested: &mut bool) {
        ui.horizontal(|ui| {
            let width = (ui.available_width() - 130.0).max(100.0);
            let (_, choice) =
                audio_source_picker(ui, &self.sources, self.selected_node.as_deref(), width);
            if let Some(choice) = choice {
                *requested = true;
                self.connect_audio_source(choice);
            }
            if ui
                .button(if *requested {
                    "Retry capture"
                } else {
                    "Connect audio"
                })
                .clicked()
            {
                *requested = true;
                if let Some(source) = self
                    .sources
                    .iter()
                    .find(|source| Some(source.node_name.as_str()) == self.selected_node.as_deref())
                    .cloned()
                    .or_else(|| default_output_source(&self.sources, None, false).cloned())
                    .or_else(|| self.sources.first().cloned())
                {
                    self.connect_audio_source(source);
                } else {
                    self.engine.refresh_sources();
                }
            }
        });
        let live = *requested
            && matches!(self.status, AudioStatus::Streaming)
            && self.engine.analysis().is_current(frame);
        ui.horizontal(|ui| {
            let (dot, _) = ui.allocate_exact_size(Vec2::splat(9.0), Sense::hover());
            ui.painter().circle_filled(
                dot.center(),
                3.5,
                if live {
                    self.theme.accent
                } else {
                    self.theme.muted
                },
            );
            ui.add(
                egui::Label::new(if *requested {
                    self.status.label()
                } else {
                    "Ready to connect"
                })
                .truncate(),
            );
        });
        if live {
            let db = 20.0 * frame.mix_rms.max(1e-9).log10();
            let level = ((db + 60.0) / 60.0).clamp(0.0, 1.0);
            ui.add(
                egui::ProgressBar::new(level)
                    .desired_width(ui.available_width())
                    .text(if level > 0.03 {
                        format!("Signal · {db:.0} dBFS")
                    } else {
                        "Play some audio to test the signal".into()
                    }),
            );
        }
        #[cfg(target_os = "macos")]
        {
            ui.weak("If macOS asks for permission, allow Symphos under Privacy & Security → Screen & System Audio Recording.");
            if matches!(self.status, AudioStatus::Error(_))
                && ui.button("Audio permissions…").clicked()
            {
                let _ = std::process::Command::new("/usr/bin/open").arg("x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture").spawn();
            }
        }
        #[cfg(not(target_os = "macos"))]
        ui.weak("Choose a PipeWire output monitor or an input device, then play audio to check the signal.");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestDir(PathBuf);
    impl TestDir {
        fn new() -> Self {
            // Parallel tests can start on the same clock tick. Claim each
            // directory exclusively so another fixture cannot clear its index.
            use std::sync::atomic::{AtomicUsize, Ordering};
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            loop {
                let path = std::env::temp_dir().join(format!(
                    "symphos-project-browser-{}-{}",
                    std::process::id(),
                    NEXT.fetch_add(1, Ordering::Relaxed)
                ));
                match std::fs::create_dir(&path) {
                    Ok(()) => return Self(path),
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                    Err(e) => panic!("Cannot create project browser fixture: {e}"),
                }
            }
        }
    }
    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn project() -> Project {
        Project {
            format: "symphos-project".into(),
            version: 2,
            scenes: crate::scenes::Book::new(crate::scenes::packs::all()[0].state.clone()),
        }
    }

    #[test]
    fn welcome_is_resumable_and_only_appears_on_first_launch() {
        let dir = TestDir::new();
        let browser = Browser::load(&dir.0, false);
        assert!(browser.open && browser.first_launch);
        let mut browser = Browser::load(&dir.0, true);
        assert!(browser.open && browser.first_launch);
        browser.finish(&dir.0);
        let browser = Browser::load(&dir.0, true);
        assert!(!browser.open && !browser.first_launch);
        let browser = Browser::load(&dir.0, false);
        assert!(!browser.open && !browser.first_launch);
        let existing = TestDir::new();
        assert!(!Browser::load(&existing.0, true).open);
    }

    #[test]
    fn recents_discover_migrate_forget_and_reopen_without_touching_projects() {
        let dir = TestDir::new();
        let path = dir.0.join("Projects/Show/Show.symphos.json");
        let project = project();
        project.save(&path).unwrap();
        std::fs::write(dir.0.join("recent-project.txt"), path.to_str().unwrap()).unwrap();
        let canonical = identity(&path);
        let mut browser = Browser::load(&dir.0, true);
        assert_eq!(browser.index.entries.len(), 1);
        assert_eq!(browser.available[&canonical], (true, false));
        assert_eq!(browser.recent_menu()[0].title, "Show");
        assert_eq!(browser.recent_path(0), Some(canonical.clone()));
        browser.forget(&dir.0, &canonical);
        let mut browser = Browser::load(&dir.0, true);
        assert!(browser.index.entries.is_empty());
        assert!(path.is_file());
        assert_eq!(
            browser.library_projects(&dir.0),
            vec![("Show".into(), canonical.clone())]
        );
        browser.remember(&dir.0, &path, &project);
        assert_eq!(browser.library_projects(&dir.0).len(), 1);
        let mut browser = Browser::load(&dir.0, true);
        assert_eq!(browser.index.entries[0].scene_count, Some(1));
        assert_eq!(browser.index.entries[0].path, canonical);
        std::fs::remove_file(&path).unwrap();
        browser.refresh();
        assert_eq!(browser.available[&canonical], (false, false));
        assert!(!browser.recent_menu()[0].available);
        assert!(browser.recent_menu()[0].title.contains("missing"));
    }

    #[test]
    fn clearing_recent_projects_survives_workspace_restoration() {
        let dir = TestDir::new();
        let path = dir.0.join("Projects/Show/Show.symphos.json");
        let project = project();
        project.save(&path).unwrap();
        let mut browser = Browser::load(&dir.0, true);
        assert_eq!(browser.recent_menu().len(), 1);
        browser.clear_recent(&dir.0);
        let mut restored = Browser::load(&dir.0, true);
        restored.remember_restored(&dir.0, &identity(&path), &project);
        assert!(restored.recent_menu().is_empty());
        assert!(path.is_file());
        restored.remember(&dir.0, &path, &project);
        assert_eq!(restored.recent_menu()[0].title, "Show");
    }

    #[test]
    fn previous_valid_revision_survives_unchanged_saves_and_corrupt_current_file() {
        let dir = TestDir::new();
        let path = dir.0.join("Show/Show.symphos.json");
        let original = project();
        original.save(&path).unwrap();
        let backup = Project::backup_path(&path);
        assert!(!backup.exists());
        let mut edited = original.clone();
        edited.scenes.current_mut().unwrap().name = "New scene name".into();
        edited.save(&path).unwrap();
        assert_eq!(
            Project::open(&backup)
                .unwrap()
                .scenes
                .current()
                .unwrap()
                .name,
            original.scenes.current().unwrap().name
        );
        let bytes = std::fs::read(&backup).unwrap();
        edited.save(&path).unwrap();
        assert_eq!(std::fs::read(&backup).unwrap(), bytes);
        std::fs::write(&path, b"damaged").unwrap();
        edited.save(&path).unwrap();
        assert_eq!(std::fs::read(&backup).unwrap(), bytes);
        assert_eq!(
            Project::resolve_open_path(path.parent().unwrap()).unwrap(),
            path
        );
    }

    #[test]
    fn project_preview_tracks_the_saved_document_and_survives_restart() {
        let dir = TestDir::new();
        let path = dir.0.join("Show/Show.symphos.json");
        let project = project();
        project.save(&path).unwrap();
        let mut browser = Browser::load(&dir.0, true);
        browser.remember(&dir.0, &path, &project);
        let ctx = egui::Context::default();
        let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(200.0, 120.0));
        browser.request_preview(&ctx, &path, rect);
        let started = browser.capture.as_ref().unwrap().started;
        let image = std::sync::Arc::new(egui::ColorImage::filled([200, 120], Color32::RED));
        let event = |user_data| egui::Event::Screenshot {
            viewport_id: egui::ViewportId::ROOT,
            user_data,
            image: image.clone(),
        };
        for (token, expected) in [
            (egui::UserData::new("scene-thumbnail"), false),
            (egui::UserData::new(("project-thumbnail", started)), true),
        ] {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(rect),
                    events: vec![event(token)],
                    ..Default::default()
                },
                |ui| {
                    browser.receive_preview(ui.ctx(), &dir.0);
                },
            );
            output.textures_delta.clear();
            assert_eq!(browser.index.entries[0].preview.is_some(), expected);
        }
        let mut browser = Browser::load(&dir.0, true);
        browser.remember(&dir.0, &path, &project);
        assert_eq!(
            browser.index.entries[0]
                .preview
                .as_ref()
                .unwrap()
                .image()
                .pixels[0],
            Color32::RED
        );
    }

    #[test]
    fn browser_gallery_renders_at_compact_and_wide_sizes() {
        let dir = TestDir::new();
        let mut browser = Browser::load(&dir.0, false);
        for (width, height) in [(640.0, 480.0), (900.0, 620.0), (1440.0, 900.0)] {
            let ctx = egui::Context::default();
            let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(width, height));
            for _ in 0..2 {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(rect),
                        ..Default::default()
                    },
                    |ui| {
                        let action = browser.show(
                            ui,
                            ui.available_rect_before_wrap(),
                            &AppTheme::default(),
                            None,
                            false,
                            |ui, _| {
                                ui.label("Ready to connect");
                            },
                        );
                        assert!(action.is_none());
                    },
                );
                assert!(
                    output
                        .shapes
                        .iter()
                        .all(|shape| shape.clip_rect.is_finite())
                );
                assert!(!output.shapes.is_empty());
                let title = output
                    .shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        egui::Shape::Text(text) if text.galley.job.text == "Welcome to Symphos" => {
                            Some(text.visual_bounding_rect())
                        }
                        _ => None,
                    })
                    .expect("welcome is visible");
                assert!(rect.contains_rect(title));
                assert!(output.shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::Text(text) if text.galley.job.text == "Audio analyzer" && rect.contains_rect(text.visual_bounding_rect()))));
                output.textures_delta.clear();
            }
        }
    }
}
