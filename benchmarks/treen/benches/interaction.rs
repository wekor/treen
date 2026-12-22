//! One keyboard edit and the resulting redraw, excluding text shaping and GPU presentation.

use gpui::*;
use std::{sync::Arc, time::Instant};
use treen_ui::{Accordion, AccordionItem, Collapsible, Resizable, ResizableGroup, ResizablePanel, Slider};

#[derive(Debug, Clone, Copy, PartialEq)]
enum Example {
    Resizable(Pixels),
    Collapsible(bool),
    Accordion(bool),
    Slider(f64),
    Interval([f64; 2]),
    Panes([f32; 3]),
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        match *self {
            Self::Resizable(width) => Resizable::new("split", "Files", "Details")
                .position(width)
                .on_resize(cx.listener(|view, &value, _, cx| {
                    *view = Self::Resizable(value);
                    cx.notify();
                }))
                .into_any_element(),
            Self::Panes(weights) => ResizableGroup::new("panes")
                .panel(ResizablePanel::new("files", "Files").weight(weights[0]))
                .panel(ResizablePanel::new("details", "Details").weight(weights[1]))
                .panel(ResizablePanel::new("rail", "Rail").fixed(px(80.)))
                .on_resize(cx.listener(|view, weights: &[f32], _, cx| {
                    *view = Self::Panes(weights.try_into().unwrap());
                    cx.notify();
                }))
                .into_any_element(),
            Self::Interval(values) => Slider::between("limits", values)
                .accessibility_label("Limits")
                .on_change(cx.listener(|view, &next, _, cx| {
                    *view = Self::Interval(next);
                    cx.notify();
                }))
                .into_any_element(),
            Self::Collapsible(open) => Collapsible::new("details", "Details")
                .open(open)
                .child("Contents")
                .on_open_change(cx.listener(|view, &value, _, cx| {
                    *view = Self::Collapsible(value);
                    cx.notify();
                }))
                .into_any_element(),
            Self::Accordion(open) => Accordion::new("group")
                .item(AccordionItem::new("one", "One").open(open).child("Contents"))
                .item(AccordionItem::new("two", "Two").child("Contents"))
                .item(AccordionItem::new("three", "Three").child("Contents"))
                .on_change(cx.listener(|view, keys: &[SharedString], _, cx| {
                    *view = Self::Accordion(!keys.is_empty());
                    cx.notify();
                }))
                .into_any_element(),
            Self::Slider(value) => Slider::new("volume")
                .accessibility_label("Volume")
                .value(value)
                .on_change(cx.listener(|view, &next, _, cx| {
                    *view = Self::Slider(next);
                    cx.notify();
                }))
                .into_any_element(),
        }
    }
}

fn run(initial: Example, changed: Example, keys: [&'static str; 2]) -> Result<()> {
    let mut app = HeadlessAppContext::new(Arc::new(NoopTextSystem::new()));
    app.update(treen_theme::init);
    let window = app.open_window(size(px(480.), px(320.)), |_, cx| cx.new(|_| initial))?;
    let view = app.update(|cx| window.root(cx).unwrap());
    app.update_window(window.into(), |_, w, cx| {
        w.draw(cx).clear(cx);
        w.focus_next(cx);
        w.draw(cx).clear(cx);
    })?;
    let keys = keys.map(|s| Keystroke::parse(s).unwrap());
    let mut times = Vec::with_capacity(600);
    for i in 0..700 {
        let keystroke = keys[i % 2].clone();
        let elapsed = app.update_window(window.into(), |_, w, cx| {
            let start = Instant::now();
            w.dispatch_keystroke(keystroke.clone(), cx);
            w.dispatch_event(KeyUpEvent { keystroke }.to_platform_input(), cx);
            w.draw(cx).clear(cx);
            let elapsed = start.elapsed();
            // Never report a fast frame for a key that missed its target.
            assert_eq!(*view.read(cx), [changed, initial][i % 2]);
            elapsed
        })?;
        if i >= 100 {
            times.push(elapsed);
        }
    }
    times.sort_unstable();
    println!("{initial:?} (600 edits) p50 {:?}, p95 {:?}", times[299], times[569]);
    Ok(())
}

fn main() -> Result<()> {
    use Example::*;
    run(Resizable(px(160.)), Resizable(px(168.)), ["right", "left"])?;
    run(Collapsible(false), Collapsible(true), ["space"; 2])?;
    run(Accordion(false), Accordion(true), ["space"; 2])?;
    run(Slider(50.), Slider(51.), ["up", "down"])?;
    run(Interval([20., 80.]), Interval([21., 80.]), ["right", "left"])?;
    run(Panes([200., 200., 1.]), Panes([208., 192., 1.]), ["right", "left"])
}
