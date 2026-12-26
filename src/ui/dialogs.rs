//! Hộp thoại dựng sẵn (Dialog / AlertDialog của GPUI Kit) cho các thao tác file và tài khoản.
//!
//! Mỗi hàm nhận dữ liệu thuần + callback nên logic nghiệp vụ nằm ở `app/*.rs`.
//! Dialog do `Root` tự vẽ; hàm dựng có thể bị gọi lại khi vẽ lại nên chỉ dựng nhẹ,
//! còn các thực thể bền (ô nhập) được tạo trước và truyền vào bằng handle.
//!
//! Lưu ý API (GPUI Kit 0.13): `Dialog::footer` nhận MỘT PHẦN TỬ (không phải closure như ví dụ cũ
//! trong tài liệu) và khi đã đặt footer thì `button_props` bị bỏ qua - các nút tự vẽ bằng `dialog_footer`.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::component::{
    ActiveTheme as _, WindowExt as _,
    button::{Button, ButtonVariant, ButtonVariants as _},
    h_flex,
    input::{Input, InputState, Textarea, TextareaState},
    notification::Notification,
    v_flex,
};
use gpui_kit::*;

use crate::app::PeaDriveApp;
use crate::i18n::{Key, and_more, t};
use crate::keys;
use crate::state::PaneKind;
use crate::ui::icons;

/// Gọi khi bấm OK / Enter trong hộp thoại nhập: `true` = đóng hộp thoại, `false` = giữ mở (dữ liệu không hợp lệ).
pub(crate) type NameSubmit =
    Rc<dyn Fn(&mut PeaDriveApp, String, &mut Window, &mut Context<PeaDriveApp>) -> bool>;

/// Gọi khi người dùng đồng ý trong hộp thoại xác nhận.
pub(crate) type ConfirmFn = Rc<dyn Fn(&mut PeaDriveApp, &mut Window, &mut Context<PeaDriveApp>)>;

type CommitFn = Rc<dyn Fn(&mut Window, &mut App) -> bool>;

/// Số link hiện trong hộp thoại chia sẻ (nút sao chép vẫn lấy đủ tất cả).
const SHARE_PREVIEW: usize = 50;

/// Chân hộp thoại: các nút canh phải.
pub(crate) fn dialog_footer(buttons: Vec<Button>) -> Div {
    h_flex().w_full().gap_2().justify_end().children(buttons)
}

impl PeaDriveApp {
    /// Hộp thoại một ô nhập (Tạo thư mục / Đổi tên / Thêm tài khoản). Enter = OK, Esc = hủy.
    /// `hint` là dòng chú thích phía trên ô nhập.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn open_name_dialog(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        title: String,
        hint: Option<String>,
        ok_text: &'static str,
        cancel_text: &'static str,
        initial: String,
        // Số byte đầu của `initial` được bôi đen sẵn, để gõ là thay luôn.
        select_to: usize,
        submit: NameSubmit,
    ) {
        let view = cx.entity();
        let input = cx.new(|cx| InputState::new(window, cx).default_value(initial));
        let first_open = Cell::new(true);

        window.open_dialog(cx, move |dialog, window, cx| {
            // Đưa con trỏ vào ô nhập đúng một lần (hàm dựng có thể chạy lại).
            if first_open.replace(false) {
                input.focus_handle(cx).focus(window, cx);
                input.update(cx, |state, cx| state.set_selected_range(0..select_to, cx));
            }
            let muted = cx.theme().muted_foreground;

            // Dùng chung cho nút OK và phím Enter.
            let commit: CommitFn = {
                let view = view.clone();
                let input = input.clone();
                let submit = submit.clone();
                Rc::new(move |window: &mut Window, cx: &mut App| -> bool {
                    let text = input.read(cx).value().to_string();
                    view.update(cx, |this, cx| submit(this, text, window, cx))
                })
            };
            let ok_commit = commit.clone();

            let mut body = v_flex().gap_2();
            if let Some(text) = &hint {
                body = body.child(div().text_sm().text_color(muted).child(text.clone()));
            }
            body = body.child(Input::new(&input));

            dialog
                .title(title.clone())
                .w(px(440.))
                .child(body)
                .footer(dialog_footer(vec![
                    Button::new("dlg-cancel")
                        .label(cancel_text)
                        .on_click(|_, window, cx| {
                            window.close_dialog(cx);
                        }),
                    Button::new("dlg-ok")
                        .primary()
                        .label(ok_text)
                        .on_click(move |_, window, cx| {
                            if ok_commit(window, cx) {
                                window.close_dialog(cx);
                            }
                        }),
                ]))
                .on_ok(move |_, window, cx| commit(window, cx))
        });
    }

    /// Hộp thoại xác nhận (thùng rác / xóa vĩnh viễn / gỡ tài khoản). `danger` = nút đồng ý màu đỏ.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn open_confirm_dialog(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        title: String,
        description: String,
        ok_text: &'static str,
        cancel_text: &'static str,
        danger: bool,
        on_ok: ConfirmFn,
    ) {
        let view = cx.entity();

        window.open_alert_dialog(cx, move |alert, _, _| {
            let view = view.clone();
            let on_ok = on_ok.clone();
            let alert = alert
                .title(title.clone())
                .description(description.clone())
                .show_cancel(true)
                .ok_text(ok_text)
                .cancel_text(cancel_text);
            let alert = if danger {
                alert.ok_variant(ButtonVariant::Danger)
            } else {
                alert
            };
            alert.on_ok(move |_, window, cx| {
                view.update(cx, |this, cx| on_ok(this, window, cx));
                true
            })
        });
    }

    /// Hộp thoại chia sẻ: liệt kê link của từng mục + nút sao chép tất cả.
    pub(crate) fn open_share_dialog(
        &mut self,
        links: Vec<(String, String)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let lang = self.lang;
        let title = t(lang, Key::Share);
        let hint = t(lang, Key::ShareHint);
        let copy_text = t(lang, Key::CopyLink);
        let close_text = t(lang, Key::Close);
        let copied = t(lang, Key::ToastLinkCopied);
        let all_links = links
            .iter()
            .map(|(_, link)| link.as_str())
            .collect::<Vec<_>>()
            .join("\n");

        window.open_dialog(cx, move |dialog, _, cx| {
            let muted = cx.theme().muted_foreground;

            let mut list = v_flex()
                .id("share-links")
                .gap_3()
                .max_h(px(240.))
                .overflow_y_scroll();
            for (name, link) in links.iter().take(SHARE_PREVIEW) {
                list = list.child(
                    v_flex()
                        .flex_none()
                        .gap_0p5()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .child(name.clone()),
                        )
                        .child(div().text_xs().text_color(muted).child(link.clone())),
                );
            }
            if let Some(rest) = links.len().checked_sub(SHARE_PREVIEW).filter(|rest| *rest > 0) {
                list = list.child(
                    div()
                        .flex_none()
                        .text_xs()
                        .text_color(muted)
                        .child(and_more(lang, rest)),
                );
            }

            let payload = all_links.clone();
            dialog
                .title(title)
                .w(px(540.))
                .child(
                    v_flex()
                        .gap_3()
                        .child(div().text_sm().text_color(muted).child(hint))
                        .child(list),
                )
                .footer(dialog_footer(vec![
                    Button::new("share-close")
                        .label(close_text)
                        .on_click(|_, window, cx| {
                            window.close_dialog(cx);
                        }),
                    Button::new("share-copy")
                        .primary()
                        .icon(icons::copy())
                        .label(copy_text)
                        .on_click(move |_, window, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(payload.clone()));
                            window.push_notification(Notification::success(copied), cx);
                        }),
                ]))
        });
    }

    /// Bảng phím tắt (F1).
    pub(crate) fn action_open_shortcuts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let lang = self.lang;
        let title = t(lang, Key::ShortcutsTitle);
        let close_text = t(lang, Key::Close);
        self.account_menu_open = false;
        self.smart_menu_open = false;
        cx.notify();

        window.open_dialog(cx, move |dialog, _, cx| {
            let muted = cx.theme().muted_foreground;
            let chip = cx.theme().muted;
            // Không tự đặt chiều cao: thân hộp thoại đã tự cuộn (có thanh cuộn) khi cửa sổ thấp.
            let mut list = v_flex().gap_1();
            for (label, combo) in keys::shortcut_rows(lang) {
                list = list.child(
                    h_flex()
                        .w_full()
                        .flex_none()
                        .gap_3()
                        .justify_between()
                        .text_sm()
                        .child(div().min_w_0().child(t(lang, label)))
                        .child(
                            div()
                                .flex_none()
                                .px_2()
                                .rounded(px(4.))
                                .bg(chip)
                                .text_xs()
                                .text_color(muted)
                                .child(combo),
                        ),
                );
            }
            dialog
                .title(title)
                .w(px(580.))
                .child(list)
                .footer(dialog_footer(vec![
                    Button::new("shortcuts-close")
                        .label(close_text)
                        .on_click(|_, window, cx| {
                            window.close_dialog(cx);
                        }),
                ]))
        });
    }

    /// Hộp thoại "Chọn theo danh sách tên": ô nhiều dòng + nút chọn tệp .txt + Áp dụng.
    pub(crate) fn open_import_dialog(
        &mut self,
        kind: PaneKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let lang = self.lang;
        let title = t(lang, Key::ImportTitle);
        let description = t(lang, Key::ImportDesc);
        let pick_text = t(lang, Key::PickTxt);
        let cancel_text = t(lang, Key::Cancel);
        let apply_text = t(lang, Key::Apply);

        let view = cx.entity();
        let state = cx.new(|cx| {
            TextareaState::new(window, cx)
                .rows(8)
                .placeholder(t(lang, Key::ImportPlaceholder))
        });

        window.open_dialog(cx, move |dialog, _, cx| {
            let muted = cx.theme().muted_foreground;

            let apply: CommitFn = {
                let view = view.clone();
                let state = state.clone();
                Rc::new(move |window: &mut Window, cx: &mut App| -> bool {
                    let text = state.read(cx).value().to_string();
                    view.update(cx, |this, cx| this.apply_name_list(kind, &text, window, cx))
                })
            };
            let pick_view = view.clone();
            let pick_state = state.clone();

            dialog
                .title(title)
                .w(px(540.))
                .child(
                    v_flex()
                        .gap_3()
                        .child(div().text_sm().text_color(muted).child(description))
                        .child(Textarea::new(&state)),
                )
                .footer(dialog_footer(vec![
                    Button::new("import-pick")
                        .label(pick_text)
                        .on_click(move |_, window, cx| {
                            // Nội dung tệp được đổ vào ô nhập, hộp thoại vẫn mở để xem lại.
                            pick_view.update(cx, |this, cx| {
                                this.action_import_pick(pick_state.clone(), window, cx)
                            });
                        }),
                    Button::new("import-cancel")
                        .label(cancel_text)
                        .on_click(|_, window, cx| {
                            window.close_dialog(cx);
                        }),
                    Button::new("import-apply")
                        .primary()
                        .label(apply_text)
                        .on_click(move |_, window, cx| {
                            if apply(window, cx) {
                                window.close_dialog(cx);
                            }
                        }),
                ]))
        });
    }
}
