// GPUI 0.3 derives resolve their paths from ::gpui in the client crate.
extern crate self as gpui;

use treen::gpui::*;
use treen::{Button, IconName};

actions!(example, [CopyName]);

#[derive(IntoElement)]
struct Toolbar;

impl RenderOnce for Toolbar {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div().flex().child(
            Button::new("copy")
                .icon(IconName::Copy)
                .label("Copy name")
                .on_click(|_, window, cx| window.dispatch_action(Box::new(CopyName), cx)),
        )
    }
}

struct Editor;

impl Render for Editor {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(Toolbar)
    }
}

mod tests {
    use super::{CopyName, Editor};
    use treen::gpui::{ClipboardItem, Modifiers, TestAppContext, VisualTestContext, WindowOptions, point, px};

    #[test]
    fn applying_a_theme_never_replaces_the_current_one_on_error() {
        use std::path::Path;
        use treen::apply_theme;
        use treen::theme::{self, ActiveTheme as _, ThemeError};

        let app = TestAppContext::single();
        app.update(|cx| {
            let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/theme/dark.json");
            theme::apply(&file, cx).unwrap();
            assert!(cx.theme().is_dark());
            let ocean = r#"{"name":"Ocean","tokens":{"spacing":{"s8":12},"radius":{"r8":7.5,"r18":20},"icon":{"i16":18}}}"#;
            apply_theme(ocean, cx).unwrap();
            assert_eq!(cx.theme().name(), "Ocean");
            assert!(!cx.theme().is_dark());

            let unreadable = file.join("missing.json");
            assert!(matches!(
                theme::apply(&unreadable, cx),
                Err(ThemeError::File { path, source }) if path == unreadable && matches!(*source, ThemeError::ReadFile(_))
            ));
            // A string that happens to be a valid path must never read a file.
            for text in [file.to_str().unwrap(), "{", "[]"] {
                assert!(matches!(theme::apply(text, cx), Err(ThemeError::InvalidJson(_))));
            }
            let invalid_name = r#"{"name":" "}"#;
            let invalid_tokens = r#"{"tokens":{"spacing":{"s8":-1}}}"#;
            assert!(matches!(theme::apply(invalid_name, cx), Err(ThemeError::InvalidName)));
            assert!(matches!(
                theme::apply(invalid_tokens, cx),
                Err(ThemeError::InvalidTokens(_))
            ));
            assert_eq!(cx.theme().name(), "Ocean");
            assert_eq!(cx.theme().space().s8, px(12.));
            assert_eq!(cx.theme().radius().r8, px(7.5));
            assert_eq!(cx.theme().radius().r18, px(20.));
            assert_eq!(cx.theme().icon().i16.to_pixels(px(16.)), px(18.));
            theme::apply("{}", cx).unwrap();
            assert_eq!(cx.theme().space().s8, px(8.));
            assert_eq!(cx.theme().radius().r8, px(8.));
            assert_eq!(cx.theme().radius().r18, px(18.));
            assert_eq!(cx.theme().icon().i16.to_pixels(px(16.)), px(16.));
        });
    }

    #[test]
    fn picker_and_form_spacing_follow_independent_theme_overrides() {
        use treen::{Size, apply_theme, form_groups, picker_trigger, prelude::*};

        let app = TestAppContext::single();
        app.update(|cx| {
            apply_theme(r#"{"tokens":{"spacing":{"s6":7,"s10":11,"s20":22}}}"#, cx).unwrap();
            let mut picker = picker_trigger("choice", Size::Medium, false, cx);
            assert_eq!(picker.style().gap.width, Some(px(7.).into()));
            assert_eq!(picker.style().padding.left, Some(px(11.).into()));
            assert_eq!(picker.style().padding.right, Some(px(8.).into()));
            assert_eq!(form_groups([], cx).style().gap.height, Some(px(22.).into()));
        });
    }

    #[test]
    fn the_public_select_and_field_accept_the_same_state_as_base() {
        use treen::{MissingSelection, Select, SelectItem, SelectState, base, field, prelude::*};

        let app = TestAppContext::single();
        app.update(|cx| {
            let state: Entity<base::select::SelectState> = cx.new(|cx| {
                SelectState::with_values(vec![SelectItem::new("a", "Alpha")], &["a"], cx)
                    .missing_selection(MissingSelection::Retain)
                    .searchable(true)
            });
            let _ = field().label("Team").child(Select::new(&state));
            assert_eq!(state.read(cx).selected_values(), ["a"]);
        });
    }

    #[test]
    fn menu_examples_need_only_the_public_treen_imports() {
        use treen::{
            Button, ContextMenu as _, ContextMenuItem, ContextMenuSub, DropdownMenu as _, DropdownMenuItem,
            DropdownMenuSub, prelude::*,
        };

        let dropdown = Button::new("more").label("More").dropdown_menu(|menu, _, _| {
            menu.item(DropdownMenuSub::new("Share", |menu, _, _| {
                menu.item(DropdownMenuItem::new("Copy link"))
            }))
        });
        let _ = div()
            .id("target")
            .focusable()
            .tab_stop(true)
            .child(dropdown)
            .context_menu(|menu, _, _| {
                menu.item(ContextMenuSub::new("Share", |menu, _, _| {
                    menu.item(ContextMenuItem::new("Copy link"))
                }))
            });
    }

    #[test]
    fn a_locale_change_refreshes_cached_views_in_both_windows() {
        use std::sync::Arc;
        use treen::gpui::*;

        struct Label(String);
        impl Render for Label {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                self.0 = treen::rust_i18n::locale().to_string();
                div().child(self.0.clone())
            }
        }

        struct Page(Entity<Label>);
        impl Render for Page {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                self.0.clone().cached(StyleRefinement::default().size(px(80.)))
            }
        }

        let mut app = HeadlessAppContext::new(Arc::new(NoopTextSystem::new()));
        let windows = [(); 2].map(|_| {
            app.open_window(size(px(100.), px(100.)), |_, cx| {
                cx.new(|cx| Page(cx.new(|_| Label(String::new()))))
            })
            .unwrap()
        });
        for locale in ["en", "zh-CN", "en"] {
            app.update(|cx| treen::set_locale(locale, cx));
            for handle in windows {
                app.update_window(handle.into(), |_, window, cx| window.draw(cx).clear(cx))
                    .unwrap();
                handle
                    .read_with(&app, |page, cx| assert_eq!(page.0.read(cx).0, locale))
                    .unwrap();
            }
        }
    }

    #[treen::gpui::test]
    async fn a_treen_button_dispatches_a_native_action(cx: &mut TestAppContext) {
        let window = cx
            .update(|cx| {
                cx.on_action(|_: &CopyName, cx| cx.write_to_clipboard(ClipboardItem::new_string("Treen".into())));
                cx.open_window(WindowOptions::default(), treen::init(|_, _| Editor))
            })
            .await
            .unwrap();
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.simulate_click(point(px(12.), px(12.)), Modifiers::default());
        assert_eq!(
            cx.read_from_clipboard().and_then(|item| item.text()).as_deref(),
            Some("Treen")
        );
    }
}
