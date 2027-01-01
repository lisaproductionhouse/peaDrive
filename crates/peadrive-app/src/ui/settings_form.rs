//! Modal Cài đặt (Ctrl+, / Cmd+,): bốn thông số hiệu năng chỉnh bằng bộ tăng / giảm.
//! Form là view riêng (state riêng) nên tự vẽ lại khi bấm; chỉ khi bấm "Lưu" mới ghi vào cài đặt của app.

use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, IconName, Sizable as _, WindowExt as _,
    button::{Button, ButtonVariants as _},
    switch::Switch,
    h_flex, v_flex,
};
use gpui_kit::*;

use crate::app::PeaDriveApp;
use crate::i18n::{Key, Lang, t};
use crate::state::AppSettings;
use crate::ui::dialogs::dialog_footer;
use crate::ui::palette::Palette;

/// Bốn thông số hiệu năng.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Field {
    Workers,
    Chunk,
    Ring,
    Parallel,
}

impl Field {
    const ALL: [Field; 4] = [Field::Workers, Field::Chunk, Field::Ring, Field::Parallel];

    /// (nhỏ nhất, lớn nhất).
    fn range(self) -> (u32, u32) {
        match self {
            Field::Workers => (1, 32),
            Field::Chunk => (1, 256),
            Field::Ring => (8, 1024),
            Field::Parallel => (1, 10),
        }
    }

    /// Chunk và ring buffer đổi theo bội 2 (1, 2, 4, 8...); số worker và số tệp song song đổi từng đơn vị.
    fn doubling(self) -> bool {
        matches!(self, Field::Chunk | Field::Ring)
    }

    fn get(self, s: &AppSettings) -> u32 {
        match self {
            Field::Workers => s.workers_per_file,
            Field::Chunk => s.chunk_mib,
            Field::Ring => s.ring_buffer_mib,
            Field::Parallel => s.parallel_files,
        }
    }

    fn set(self, s: &mut AppSettings, value: u32) {
        match self {
            Field::Workers => s.workers_per_file = value,
            Field::Chunk => s.chunk_mib = value,
            Field::Ring => s.ring_buffer_mib = value,
            Field::Parallel => s.parallel_files = value,
        }
    }

    fn title(self) -> Key {
        match self {
            Field::Workers => Key::SetWorkers,
            Field::Chunk => Key::SetChunk,
            Field::Ring => Key::SetRing,
            Field::Parallel => Key::SetParallel,
        }
    }

    fn hint(self) -> Key {
        match self {
            Field::Workers => Key::SetWorkersHint,
            Field::Chunk => Key::SetChunkHint,
            Field::Ring => Key::SetRingHint,
            Field::Parallel => Key::SetParallelHint,
        }
    }

    fn unit(self) -> &'static str {
        match self {
            Field::Chunk | Field::Ring => " MiB",
            _ => "",
        }
    }
}

/// Tuỳ chọn bật / tắt của bản cũ (quota & toàn vẹn) và tự tiếp tục tác vụ dở.
#[derive(Clone, Copy)]
enum Toggle {
    CopyFallback,
    KeepCopy,
    VerifyMd5,
    AutoResume,
}

impl Toggle {
    const ALL: [Toggle; 4] = [
        Toggle::CopyFallback,
        Toggle::KeepCopy,
        Toggle::VerifyMd5,
        Toggle::AutoResume,
    ];

    fn get(self, s: &AppSettings) -> bool {
        match self {
            Toggle::CopyFallback => s.copy_fallback,
            Toggle::KeepCopy => s.keep_copy,
            Toggle::VerifyMd5 => s.verify_md5,
            Toggle::AutoResume => s.auto_resume,
        }
    }

    fn set(self, s: &mut AppSettings, on: bool) {
        match self {
            Toggle::CopyFallback => s.copy_fallback = on,
            Toggle::KeepCopy => s.keep_copy = on,
            Toggle::VerifyMd5 => s.verify_md5 = on,
            Toggle::AutoResume => s.auto_resume = on,
        }
    }

    fn title(self) -> Key {
        match self {
            Toggle::CopyFallback => Key::SetCopyFallback,
            Toggle::KeepCopy => Key::SetKeepCopy,
            Toggle::VerifyMd5 => Key::SetVerifyMd5,
            Toggle::AutoResume => Key::SetAutoResume,
        }
    }

    fn hint(self) -> Key {
        match self {
            Toggle::CopyFallback => Key::SetCopyFallbackHint,
            Toggle::KeepCopy => Key::SetKeepCopyHint,
            Toggle::VerifyMd5 => Key::SetVerifyMd5Hint,
            Toggle::AutoResume => Key::SetAutoResumeHint,
        }
    }
}

pub struct SettingsForm {
    lang: Lang,
    /// Giao diện tối? (form là view riêng nên cần biết để chọn màu).
    dark: bool,
    values: AppSettings,
}

impl SettingsForm {
    pub fn new(lang: Lang, dark: bool, values: AppSettings) -> Self {
        Self { lang, dark, values }
    }

    pub fn values(&self) -> AppSettings {
        self.values.clone()
    }

    fn reset(&mut self, cx: &mut Context<Self>) {
        self.values = AppSettings::default();
        cx.notify();
    }

    fn step(&mut self, field: Field, up: bool, cx: &mut Context<Self>) {
        let (min, max) = field.range();
        let current = field.get(&self.values);
        let next = if field.doubling() {
            if up {
                current.saturating_mul(2)
            } else {
                current / 2
            }
        } else if up {
            current + 1
        } else {
            current.saturating_sub(1)
        };
        field.set(&mut self.values, next.clamp(min, max));
        cx.notify();
    }
}

impl Render for SettingsForm {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pal = Palette::from_app(cx, self.dark);
        let lang = self.lang;
        // Số hiển thị bằng font đơn cách trong ô cố định bề rộng nên đổi giá trị không làm xô hàng.
        let mono: SharedString = cx.theme().mono_font_family.clone();

        let mut rows = v_flex().w_full();
        for (ix, field) in Field::ALL.into_iter().enumerate() {
            let value = field.get(&self.values);
            let (min, max) = field.range();

            let stepper = h_flex()
                .gap_1()
                .items_center()
                .child(
                    Button::new(("set-minus", ix))
                        .small()
                        .icon(IconName::Minus)
                        .disabled(value <= min)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.step(field, false, cx);
                        })),
                )
                .child(
                    h_flex()
                        .w(px(92.))
                        .flex_none()
                        .justify_center()
                        .font_family(mono.clone())
                        .text_sm()
                        .child(format!("{value}{}", field.unit())),
                )
                .child(
                    Button::new(("set-plus", ix))
                        .small()
                        .icon(IconName::Plus)
                        .disabled(value >= max)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.step(field, true, cx);
                        })),
                );

            rows = rows.child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .py_2()
                    .border_b_1()
                    .border_color(pal.border.opacity(0.6))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_0p5()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(t(lang, field.title())),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(pal.muted_fg)
                                    .child(t(lang, field.hint())),
                            ),
                    )
                    .child(stepper),
            );
        }

        // Ghi chú này nói về các thông số hiệu năng phía trên.
        rows = rows.child(
            div()
                .pt_2()
                .text_xs()
                .text_color(pal.muted_fg)
                .child(t(lang, Key::SetNote)),
        );
        rows = rows.child(
            div()
                .pt_3()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(pal.muted_fg)
                .child(t(lang, Key::SetQuotaSection)),
        );
        for (ix, toggle) in Toggle::ALL.into_iter().enumerate() {
            let checked = toggle.get(&self.values);
            // "Giữ bản copy" chỉ có nghĩa khi có copy.
            let disabled = matches!(toggle, Toggle::KeepCopy) && !self.values.copy_fallback;
            rows = rows.child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .py_2()
                    .border_b_1()
                    .border_color(pal.border.opacity(0.6))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_0p5()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(t(lang, toggle.title())),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(pal.muted_fg)
                                    .child(t(lang, toggle.hint())),
                            ),
                    )
                    .child(
                        Switch::new(("set-toggle", ix))
                            .checked(checked)
                            .disabled(disabled)
                            .on_click(cx.listener(move |this, on: &bool, _, cx| {
                                toggle.set(&mut this.values, *on);
                                cx.notify();
                            })),
                    ),
            );
        }

        // Cửa sổ thấp (tối thiểu 640px) thì phần thân cuộn được, nút Lưu vẫn thấy.
        let max_height = window.viewport_size().height - px(190.);
        v_flex()
            .id("settings-body")
            .w_full()
            .max_h(max_height)
            .overflow_y_scroll()
            .pr_2()
            .child(rows)
    }
}

impl PeaDriveApp {
    /// Mở Modal Cài đặt (nút ở header hoặc phím tắt Ctrl+, / Cmd+,).
    pub(crate) fn action_open_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Đang bị khóa vì bắt buộc cập nhật thì không mở được gì.
        if self.is_update_locked() {
            return;
        }
        self.account_menu_open = false;
        self.smart_menu_open = false;
        cx.notify();

        let lang = self.lang;
        let dark = self.dark;
        let values = self.settings.clone();
        let view = cx.entity();
        let form = cx.new(|_| SettingsForm::new(lang, dark, values));

        let title = t(lang, Key::SettingsTitle);
        let reset_text = t(lang, Key::SetReset);
        let cancel_text = t(lang, Key::Cancel);
        let save_text = t(lang, Key::Save);

        window.open_dialog(cx, move |dialog, _, _| {
            let reset_form = form.clone();
            let save_form = form.clone();
            let save_view = view.clone();
            dialog
                .title(title)
                .w(px(540.))
                .child(AnyView::from(form.clone()))
                .footer(dialog_footer(vec![
                    Button::new("settings-reset")
                        .label(reset_text)
                        .on_click(move |_, _, cx| {
                            reset_form.update(cx, |form, cx| form.reset(cx));
                        }),
                    Button::new("settings-cancel")
                        .label(cancel_text)
                        .on_click(|_, window, cx| {
                            window.close_dialog(cx);
                        }),
                    Button::new("settings-save")
                        .primary()
                        .label(save_text)
                        .on_click(move |_, window, cx| {
                            let values = save_form.read(cx).values();
                            save_view.update(cx, |this, cx| this.save_settings(values, window, cx));
                            window.close_dialog(cx);
                        }),
                ]))
        });
    }
}
