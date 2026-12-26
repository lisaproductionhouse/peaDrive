//! Smart Upload (giao diện): modal cấu hình thư mục theo dõi.
//!
//! Form là một view riêng (`SmartUploadForm`) có state riêng - thư mục đã chọn, các định dạng đã bật -
//! nên tự vẽ lại khi người dùng bấm, độc lập với hàm dựng hộp thoại (có thể bị gọi lại nhiều lần).

use std::collections::HashSet;

use gpui_kit::component::{
    Icon, IconName, Sizable as _, WindowExt as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{Input, InputState},
    notification::Notification,
    v_flex,
};
use gpui_kit::*;

use crate::app::{PeaDriveApp, picked_paths};
use crate::data::SmartConfig;
use crate::i18n::{Key, Lang, smart_dest, t};
use crate::state::{PHOTO_KINDS, VIDEO_KINDS};
use crate::ui::dialogs::dialog_footer;
use crate::ui::icons;
use crate::ui::palette::Palette;

pub struct SmartUploadForm {
    lang: Lang,
    /// Giao diện tối? (form là view riêng nên cần biết để chọn màu).
    dark: bool,
    /// Nơi đến trên Drive (chỉ hiển thị).
    dest: String,
    source: Option<String>,
    selected: HashSet<&'static str>,
    /// Ô nhập các đuôi tùy ý, ví dụ ".braw, .r3d".
    custom: Entity<InputState>,
}

impl SmartUploadForm {
    pub fn new(lang: Lang, dark: bool, dest: String, custom: Entity<InputState>) -> Self {
        // Mặc định bật sẵn vài định dạng phổ biến.
        let selected: HashSet<&'static str> = ["MP4", "MOV", "ARW", "JPG"].into_iter().collect();
        Self {
            lang,
            dark,
            dest,
            source: None,
            selected,
            custom,
        }
    }

    /// Cấu hình hiện tại: đuôi đã bật (theo thứ tự Video, Ảnh) + đuôi tự nhập, không trùng.
    pub fn config(&self, cx: &App) -> SmartConfig {
        let mut kinds: Vec<String> = VIDEO_KINDS
            .iter()
            .copied()
            .chain(PHOTO_KINDS.iter().copied())
            .filter(|kind| self.selected.contains(*kind))
            .map(|kind| kind.to_string())
            .collect();
        for ext in parse_custom_exts(&self.custom.read(cx).value()) {
            if !kinds.contains(&ext) {
                kinds.push(ext);
            }
        }
        SmartConfig {
            source: self.source.clone(),
            kinds,
        }
    }

    fn toggle_ext(&mut self, ext: &'static str, cx: &mut Context<Self>) {
        if !self.selected.remove(ext) {
            self.selected.insert(ext);
        }
        cx.notify();
    }

    /// Nút "Chọn…": hộp thoại chọn thư mục của hệ điều hành.
    fn choose_source(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let prompt = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: None,
        });
        cx.spawn_in(window, async move |this, cx| {
            let outcome = picked_paths(prompt.await);
            let _ = this.update_in(cx, |form, window, cx| match outcome {
                Ok(paths) => {
                    if let Some(path) = paths.and_then(|p| p.into_iter().next()) {
                        form.source = Some(path.display().to_string());
                        cx.notify();
                    }
                }
                Err(()) => {
                    let message = t(form.lang, Key::ErrPicker);
                    window.push_notification(Notification::error(message), cx);
                }
            });
        })
        .detach();
    }

    /// Một hàng chip định dạng: nhãn nhóm + các chip bật / tắt được.
    fn chip_row(
        &self,
        pal: Palette,
        label: &'static str,
        kinds: &[&'static str],
        first_id: usize,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut chips = h_flex().flex_1().min_w_0().flex_wrap().gap_1p5();
        for (i, ext) in kinds.iter().copied().enumerate() {
            let on = self.selected.contains(ext);
            let mut chip = div()
                .id(("smart-ext", first_id + i))
                .h(px(26.))
                .px_2p5()
                .flex()
                .items_center()
                .gap_1()
                .rounded_full()
                .border_1()
                .cursor_pointer()
                .text_xs()
                .font_weight(FontWeight::MEDIUM);
            if on {
                chip = chip
                    .border_color(pal.primary)
                    .bg(pal.primary.opacity(0.16))
                    .text_color(pal.primary);
            } else {
                let hover = pal.accent.opacity(0.5);
                chip = chip
                    .border_color(pal.border)
                    .text_color(pal.muted_fg)
                    .hover(move |style| style.bg(hover));
            }
            chip = chip.on_click(cx.listener(move |this, _, _, cx| {
                this.toggle_ext(ext, cx);
            }));
            if on {
                chip = chip.child(Icon::new(IconName::Check).xsmall());
            }
            chips = chips.child(chip.child(ext));
        }

        h_flex()
            .gap_3()
            .items_start()
            .child(
                div()
                    .w(px(56.))
                    .flex_none()
                    .pt_1()
                    .text_xs()
                    .text_color(pal.muted_fg)
                    .child(label),
            )
            .child(chips)
    }
}

impl Render for SmartUploadForm {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pal = Palette::from_app(cx, self.dark);
        let lang = self.lang;

        let source_text = match &self.source {
            Some(path) => div().min_w_0().truncate().child(path.clone()),
            None => div()
                .min_w_0()
                .truncate()
                .text_color(pal.muted_fg)
                .child(t(lang, Key::SmartNoSource)),
        };
        let source_box = div()
            .flex_1()
            .min_w_0()
            .h(px(32.))
            .px_3()
            .flex()
            .items_center()
            .rounded_md()
            .border_1()
            .border_color(pal.border)
            .bg(pal.muted.opacity(0.25))
            .text_sm()
            .child(source_text);

        v_flex()
            .w_full()
            .gap_4()
            .child(
                div()
                    .text_sm()
                    .text_color(pal.muted_fg)
                    .child(t(lang, Key::SmartDesc)),
            )
            .child(
                v_flex()
                    .gap_1p5()
                    .child(section_label(pal, t(lang, Key::SmartSource)))
                    .child(
                        h_flex().gap_2().items_center().child(source_box).child(
                            Button::new("smart-choose")
                                .small()
                                .icon(IconName::Folder)
                                .label(t(lang, Key::SmartChoose))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.choose_source(window, cx);
                                })),
                        ),
                    ),
            )
            .child(
                v_flex()
                    .gap_2()
                    .child(section_label(pal, t(lang, Key::SmartFormats)))
                    .child(self.chip_row(pal, t(lang, Key::SmartVideo), &VIDEO_KINDS, 0, cx))
                    .child(self.chip_row(pal, t(lang, Key::SmartPhoto), &PHOTO_KINDS, 10, cx))
                    .child(
                        h_flex()
                            .gap_3()
                            .items_center()
                            .child(
                                div()
                                    .w(px(56.))
                                    .flex_none()
                                    .text_xs()
                                    .text_color(pal.muted_fg)
                                    .child(t(lang, Key::SmartOther)),
                            )
                            .child(div().flex_1().child(Input::new(&self.custom).small())),
                    ),
            )
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .bg(pal.muted.opacity(0.25))
                    .text_xs()
                    .text_color(pal.muted_fg)
                    .child(icons::upload().xsmall())
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .child(smart_dest(lang, &self.dest)),
                    ),
            )
    }
}

fn section_label(pal: Palette, text: &'static str) -> Div {
    div()
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(pal.muted_fg)
        .child(text)
}

/// ".braw, .r3d" -> ["BRAW", "R3D"] (bỏ dấu chấm, viết hoa, chỉ giữ chữ-số, tối đa 10 ký tự).
fn parse_custom_exts(text: &str) -> Vec<String> {
    text.split(|c: char| c == ',' || c == ';' || c.is_whitespace())
        .map(|part| part.trim().trim_start_matches('.').to_uppercase())
        .filter(|ext| {
            !ext.is_empty() && ext.len() <= 10 && ext.chars().all(|c| c.is_ascii_alphanumeric())
        })
        .collect()
}

impl PeaDriveApp {
    /// Mở modal cấu hình Smart Upload.
    pub(crate) fn action_open_smart_dialog(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.smart_menu_open = false;
        self.account_menu_open = false;
        cx.notify();

        let lang = self.lang;
        let dark = self.dark;
        let dest = self.my_drive_dest_label();
        let view = cx.entity();
        let custom = cx.new(|cx| {
            InputState::new(window, cx).placeholder(t(lang, Key::SmartCustomPlaceholder))
        });
        let form = cx.new(|_| SmartUploadForm::new(lang, dark, dest, custom));

        let title = t(lang, Key::SmartUpload);
        let cancel_text = t(lang, Key::Cancel);
        let start_text = t(lang, Key::SmartStart);

        window.open_dialog(cx, move |dialog, _, _| {
            let start_form = form.clone();
            let start_view = view.clone();
            dialog
                .title(title)
                .w(px(580.))
                .child(AnyView::from(form.clone()))
                .footer(dialog_footer(vec![
                    Button::new("smart-cancel")
                        .label(cancel_text)
                        .on_click(|_, window, cx| {
                            window.close_dialog(cx);
                        }),
                    Button::new("smart-start")
                        .primary()
                        .icon(icons::smart())
                        .label(start_text)
                        .on_click(move |_, window, cx| {
                            let config = start_form.read(cx).config(cx);
                            let ok = start_view
                                .update(cx, |this, cx| this.start_smart_upload(config, window, cx));
                            if ok {
                                window.close_dialog(cx);
                            }
                        }),
                ]))
        });
    }
}
