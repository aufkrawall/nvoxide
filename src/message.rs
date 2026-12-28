//! A message in a window of its own, for when the main window does not open. The message box
//! of Windows is always light.

use eframe::egui::{self, RichText};

use crate::app::follow_system_theme;

const SIZE: egui::Vec2 = egui::vec2(460.0, 170.0);

/// Returns when the user has closed the message.
pub fn show(title: &str, text: &str) {
    eprintln!("nvoxide: {title}. {text}");
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("nvoxide")
        .with_inner_size(SIZE)
        .with_resizable(false)
        .with_minimize_button(false)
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
    let message = Message {
        title: title.to_owned(),
        text: text.to_owned(),
        theme: None,
    };
    let result = eframe::run_native("nvoxide", options, Box::new(|_| Ok(Box::new(message))));
    if result.is_err() {
        crate::show_warning_box(title, text);
    }
}

struct Message {
    title: String,
    text: String,
    theme: Option<egui::Theme>,
}

impl Message {
    /// Returns the area that the content needs.
    fn draw(&mut self, ui: &mut egui::Ui) -> egui::Rect {
        let ctx = ui.ctx().clone();
        let theme = follow_system_theme(&ctx, &mut self.theme);
        let (mut close, mut copy) = ctx.input(|input| {
            (
                input.key_pressed(egui::Key::Escape) || input.key_pressed(egui::Key::Enter),
                input.events.contains(&egui::Event::Copy),
            )
        });
        let frame = egui::Frame::NONE
            .fill(theme.window_bg)
            .inner_margin(egui::Margin::symmetric(20, 18));
        let content = egui::CentralPanel::default().frame(frame).show(ui, |ui| {
            let content = ui.vertical(|ui| {
                let title = RichText::new(&self.title)
                    .family(egui::FontFamily::Name("Bold".into()))
                    .size(16.0);
                ui.label(title.color(theme.text_strong));
                ui.add_space(6.0);
                ui.label(&self.text);
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    close |= ui.button("Close").clicked();
                    copy |= ui.button("Copy").on_hover_text("Ctrl+C").clicked();
                });
            });
            content.response.rect
        });
        if copy {
            ctx.copy_text(format!("{}\n\n{}", self.title, self.text));
        }
        if close {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        content.inner
    }
}

impl eframe::App for Message {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: egui::Rect =
        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(SIZE.x, SIZE.y));

    #[test]
    fn it_fits_can_be_copied_and_closes() {
        let ctx = egui::Context::default();
        let mut message = Message {
            title: "nvoxide is already running".into(),
            // Longer than what is shown now.
            text: "word ".repeat(30),
            theme: None,
        };
        let mut frame = |events| {
            let input = egui::RawInput {
                screen_rect: Some(SCREEN),
                events,
                ..Default::default()
            };
            let mut content = egui::Rect::NOTHING;
            let mut output = ctx.run_ui(input, |ui| content = message.draw(ui));
            output.textures_delta.clear();
            assert!(SCREEN.shrink(10.0).contains_rect(content), "{content:?}");
            output
        };
        frame(Vec::new());
        let output = frame(vec![egui::Event::Copy]);
        let copied = &output.platform_output.commands;
        assert!(
            matches!(&copied[..], [egui::OutputCommand::CopyText(text)] if text.contains("word"))
        );
        let output = frame(vec![egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }]);
        let commands = &output.viewport_output[&egui::ViewportId::ROOT].commands;
        assert!(commands.contains(&egui::ViewportCommand::Close));
    }
}
