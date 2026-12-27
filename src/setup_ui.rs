//! The window of the setup, in the look of nvoxide.
//!
//! The header and the row of buttons are panels of their own, so long content can never push
//! the buttons out of the window.

use std::sync::mpsc;

use eframe::egui::{self, RichText};

use crate::{
    app::{Density, NpiTheme, apply_upstream_theme},
    setup::{Failure, Places, Task},
};

const SIZE: egui::Vec2 = egui::vec2(640.0, 540.0);
const LICENSE: &str = include_str!("../LICENSE");

pub fn show(places: Places, task: Task) -> eframe::Result {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("nvoxide Setup")
        .with_inner_size(SIZE)
        .with_resizable(false)
        .with_maximize_button(false);
    if let Ok(icon) = eframe::icon_data::from_png_bytes(crate::EMBEDDED_APP_ICON_PNG) {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        persist_window: false,
        centered: true,
        renderer: eframe::Renderer::Software,
        ..Default::default()
    };
    eframe::run_native(
        "nvoxide Setup",
        options,
        Box::new(|_| Ok(Box::new(SetupWindow::new(places, task)))),
    )
}

enum Page {
    License,
    Options,
    Working(mpsc::Receiver<(Places, Task, Result<(), Failure>)>),
    Done(Result<(), Failure>),
}

struct SetupWindow {
    page: Page,
    /// With the worker while it runs.
    work: Option<(Places, Task)>,
    uninstall: bool,
    installed: Option<String>,
    accepted: bool,
    theme: Option<egui::Theme>,
}

/// Name, position and whether it can be clicked, for the tests.
type Buttons = Vec<(&'static str, egui::Rect, bool)>;

impl SetupWindow {
    fn new(places: Places, task: Task) -> Self {
        let uninstall = matches!(task, Task::Uninstall);
        Self {
            page: if uninstall {
                Page::Options
            } else {
                Page::License
            },
            uninstall,
            installed: places.installed_version(),
            work: Some((places, task)),
            accepted: false,
            theme: None,
        }
    }

    fn start(&mut self, ctx: &egui::Context) {
        let Some((places, mut task)) = self.work.take() else {
            return;
        };
        let (sender, receiver) = mpsc::channel();
        self.page = Page::Working(receiver);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = task.run(&places);
            let _ = sender.send((places, task, result));
            ctx.request_repaint();
        });
    }

    fn draw(&mut self, ui: &mut egui::Ui) -> Buttons {
        let ctx = ui.ctx().clone();
        let wanted = ctx.system_theme().unwrap_or(egui::Theme::Dark);
        let name = match wanted {
            egui::Theme::Dark => "DarkTheme.xaml",
            egui::Theme::Light => "CleanWhiteTheme.xaml",
        };
        if self.theme != Some(wanted) {
            apply_upstream_theme(ctx.clone(), name, Density::Modern);
            self.theme = Some(wanted);
        }
        let theme = NpiTheme::by_name(name);

        if let Page::Working(receiver) = &self.page {
            if let Ok((places, task, result)) = receiver.try_recv() {
                // nvoxide has started in front of this window, which has nothing more to say.
                let started = matches!(&task, Task::Install(_, options) if options.launch);
                if started && result.is_ok() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                self.work = Some((places, task));
                self.page = Page::Done(result);
            } else if ctx.input(|input| input.viewport().close_requested()) {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            }
        }

        let bar = |fill, vertical| {
            egui::Frame::NONE
                .fill(fill)
                .inner_margin(egui::Margin::symmetric(20, vertical))
        };
        egui::Panel::top("setup-header")
            .resizable(false)
            .frame(bar(theme.titlebar_bg, 14))
            .show(ui, |ui| self.header(ui, &theme));
        let buttons = egui::Panel::bottom("setup-buttons")
            .resizable(false)
            .frame(bar(theme.toolbar_bg, 12))
            .show(ui, |ui| self.buttons(ui))
            .inner;
        egui::CentralPanel::default()
            .frame(bar(theme.window_bg, 18))
            .show(ui, |ui| self.content(ui, &theme));
        buttons
    }

    fn header(&self, ui: &mut egui::Ui, theme: &NpiTheme) {
        ui.horizontal(|ui| {
            let (logo, _) = ui.allocate_exact_size(egui::Vec2::splat(36.0), egui::Sense::hover());
            crate::icons::logo(ui.painter(), logo);
            ui.add_space(8.0);
            ui.vertical(|ui| {
                let name = RichText::new("nvoxide").size(20.0).strong();
                ui.label(name.color(theme.titlebar_text));
                let version = concat!("Version ", env!("CARGO_PKG_VERSION"));
                ui.label(RichText::new(version).size(12.0).color(theme.green));
            });
        });
    }

    fn content(&mut self, ui: &mut egui::Ui, theme: &NpiTheme) {
        ui.spacing_mut().item_spacing.y = 8.0;
        let title = |ui: &mut egui::Ui, text: &str| {
            ui.label(RichText::new(text).size(17.0).color(theme.text_strong));
        };
        let note = |text: String| RichText::new(text).size(12.0).color(theme.text_dim);
        let folder = self
            .work
            .as_ref()
            .map(|(places, _)| places.folder().display().to_string())
            .unwrap_or_default();
        match &self.page {
            Page::License => {
                match &self.installed {
                    Some(version) => {
                        title(ui, "Update nvoxide");
                        ui.label(format!(
                            "Version {version} is installed and will be replaced. Your settings are kept."
                        ));
                    }
                    None => {
                        title(ui, "Install nvoxide");
                        ui.label("nvoxide is free software under the MIT license:");
                    }
                }
                egui::Frame::NONE
                    .fill(theme.input_bg)
                    .stroke(egui::Stroke::new(1.0, theme.border))
                    .corner_radius(6)
                    .inner_margin(12)
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .max_height(250.0)
                            .auto_shrink([false, true])
                            .show(ui, |ui| ui.label(RichText::new(LICENSE).size(12.0)));
                    });
                ui.checkbox(&mut self.accepted, "I accept the license");
            }
            Page::Options if self.uninstall => {
                title(ui, "Remove nvoxide");
                ui.label("This removes the program and its shortcuts from this PC.");
                ui.label("Your settings and the profiles in the NVIDIA driver are kept.");
                ui.label(note(folder));
            }
            Page::Options => {
                title(ui, "Options");
                if let Some((_, Task::Install(_, options))) = &mut self.work {
                    ui.checkbox(&mut options.start_menu, "Shortcut in the Start menu");
                    ui.checkbox(&mut options.desktop, "Shortcut on the desktop");
                    ui.checkbox(&mut options.launch, "Start nvoxide when the setup is done");
                }
                ui.add_space(4.0);
                ui.label(note(format!("Folder: {folder}")));
                ui.label(note("Windows asks for administrator rights next.".into()));
            }
            Page::Working(_) => {
                title(
                    ui,
                    if self.uninstall {
                        "Removing nvoxide…"
                    } else {
                        "Installing nvoxide…"
                    },
                );
                ui.label("Please confirm when Windows asks for administrator rights.");
            }
            Page::Done(Ok(())) if self.uninstall => {
                title(ui, "nvoxide has been removed");
                ui.label(note(
                    "Windows deletes the last program file at the next restart.".into(),
                ));
            }
            Page::Done(Ok(())) => {
                title(ui, "nvoxide is installed");
                ui.label("You can remove it in Windows' list of installed apps.");
            }
            Page::Done(Err(failure)) => {
                title(ui, "That did not work");
                ui.label(RichText::new(failure.to_string()).color(theme.red));
            }
        }
    }

    fn buttons(&mut self, ui: &mut egui::Ui) -> Buttons {
        let mut buttons = Buttons::new();
        let ctx = ui.ctx().clone();
        let close = || ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let mut button = |label: &'static str, enabled: bool| {
                let button = egui::Button::new(label).min_size(egui::vec2(110.0, 30.0));
                let response = ui.add_enabled(enabled, button);
                buttons.push((label, response.rect, enabled));
                response.clicked()
            };
            match &self.page {
                Page::License => {
                    if button("Cancel", true) {
                        close();
                    }
                    if button("Next", self.accepted) {
                        self.page = Page::Options;
                    }
                }
                Page::Options => {
                    if button("Cancel", true) {
                        close();
                    }
                    let label = if self.uninstall { "Remove" } else { "Install" };
                    if button(label, true) {
                        self.start(&ctx);
                    } else if !self.uninstall && button("Back", true) {
                        self.page = Page::License;
                    }
                }
                Page::Working(_) => {
                    button("Close", false);
                }
                Page::Done(result) => {
                    let failed = result.is_err();
                    if button("Close", true) {
                        close();
                    }
                    if failed && button("Try again", true) {
                        self.start(&ctx);
                    }
                }
            }
        });
        buttons
    }
}

impl eframe::App for SetupWindow {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::setup::{Options, Step, tests::Sandbox};

    const SCREEN: egui::Rect =
        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(SIZE.x, SIZE.y));

    fn frame(ctx: &egui::Context, window: &mut SetupWindow, events: Vec<egui::Event>) -> Buttons {
        let input = egui::RawInput {
            screen_rect: Some(SCREEN),
            events,
            ..Default::default()
        };
        let mut buttons = Buttons::new();
        let mut output = ctx.run_ui(input, |ui| buttons = window.draw(ui));
        output.textures_delta.clear();
        buttons
    }

    fn click(ctx: &egui::Context, window: &mut SetupWindow, label: &str) {
        frame(ctx, window, Vec::new());
        let buttons = frame(ctx, window, Vec::new());
        let found = buttons.iter().find(|(name, _, _)| *name == label);
        let pos = found.unwrap_or_else(|| panic!("no {label}")).1.center();
        let press = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(
            ctx,
            window,
            vec![egui::Event::PointerMoved(pos), press(true)],
        );
        frame(ctx, window, vec![press(false)]);
    }

    fn check_buttons_are_visible(ctx: &egui::Context, window: &mut SetupWindow) {
        frame(ctx, window, Vec::new());
        let buttons = frame(ctx, window, Vec::new());
        assert!(!buttons.is_empty());
        for (label, rect, _) in buttons {
            assert!(SCREEN.contains_rect(rect), "{label} is at {rect:?}");
        }
    }

    fn wait(ctx: &egui::Context, window: &mut SetupWindow) {
        while matches!(window.page, Page::Working(_)) {
            std::thread::yield_now();
            frame(ctx, window, Vec::new());
        }
    }

    #[test]
    fn the_pages_lead_to_an_installation_and_back() {
        let sandbox = Sandbox::new("window");
        let places = sandbox.places.clone();
        let folder = places.folder().to_owned();
        let options = Options {
            start_menu: true,
            desktop: false,
            launch: false,
        };
        let task = Task::Install(sandbox.setup(b"program"), options);
        let ctx = egui::Context::default();
        let mut window = SetupWindow::new(places, task);

        check_buttons_are_visible(&ctx, &mut window);
        click(&ctx, &mut window, "Next");
        assert!(matches!(window.page, Page::License), "not accepted yet");
        window.accepted = true;
        click(&ctx, &mut window, "Next");
        assert!(matches!(window.page, Page::Options));
        check_buttons_are_visible(&ctx, &mut window);
        assert!(!folder.exists(), "nothing happens before Install");
        click(&ctx, &mut window, "Install");
        wait(&ctx, &mut window);
        assert!(matches!(window.page, Page::Done(Ok(()))));
        check_buttons_are_visible(&ctx, &mut window);
        assert!(folder.join("nvoxide.exe").exists());

        let (places, _) = window.work.take().expect("returned by the worker");
        let mut window = SetupWindow::new(places, Task::Uninstall);
        check_buttons_are_visible(&ctx, &mut window);
        click(&ctx, &mut window, "Remove");
        wait(&ctx, &mut window);
        assert!(matches!(window.page, Page::Done(Ok(()))));
        assert!(!folder.exists());
    }

    #[test]
    fn the_window_closes_itself_only_after_starting_nvoxide() {
        let sandbox = Sandbox::new("close");
        let failure = Failure {
            step: Step::Launch,
            code: 2,
        };
        for (launch, result, closes) in [
            (true, Ok(()), true),
            (false, Ok(()), false),
            (true, Err(failure), false),
        ] {
            let options = Options {
                start_menu: true,
                desktop: false,
                launch,
            };
            let task = Task::Install(sandbox.setup(b"program"), options);
            let (sender, receiver) = mpsc::channel();
            let mut window = SetupWindow::new(sandbox.places.clone(), Task::Uninstall);
            window.page = Page::Working(receiver);
            sender.send((sandbox.places.clone(), task, result)).unwrap();
            let ctx = egui::Context::default();
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                window.draw(ui);
            });
            output.textures_delta.clear();
            let commands = &output.viewport_output[&egui::ViewportId::ROOT].commands;
            assert_eq!(commands.contains(&egui::ViewportCommand::Close), closes);
        }
    }

    #[test]
    fn a_failure_can_be_repeated() {
        let sandbox = Sandbox::new("repeat");
        let ctx = egui::Context::default();
        let mut window = SetupWindow::new(sandbox.places.clone(), Task::Uninstall);
        window.page = Page::Done(Err(Failure {
            step: Step::Permission,
            code: 1223,
        }));
        check_buttons_are_visible(&ctx, &mut window);
        let labels: Vec<_> = frame(&ctx, &mut window, Vec::new())
            .into_iter()
            .map(|(label, _, _)| label)
            .collect();
        assert_eq!(labels, ["Close", "Try again"]);
    }
}
