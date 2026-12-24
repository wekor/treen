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
