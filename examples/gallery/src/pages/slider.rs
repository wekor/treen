use treen::Slider;
use treen::gpui::*;
use treen::theme::ActiveTheme as _;

use super::{Preview, Variant, variant};
use crate::{Gallery, tr};

pub(crate) const USAGE: Variant = variant(
    "usage",
    |p, cx| {
        Slider::new("volume")
            .accessibility_label(tr("volume"))
            .value(p.examples.usage_volume)
            .on_change(cx.listener(|this, &v, _, cx| {
                this.examples.usage_volume = v;
                cx.notify();
            }))
            .into_any_element()
    },
    |_| {
        r#"treen::Slider::new("volume")
    .accessibility_label("Volume")
    .value(self.volume)
    .on_change(cx.listener(|this, &value, _, cx| {
        this.volume = value;
        cx.notify();
    }))"#
    },
);

pub(crate) const VARIANTS: &[Variant] = &[
    variant("examples.horizontal_slider", render, |_| {
        r#"treen::Slider::new("volume").accessibility_label("Volume")
    .value(self.volume)
    .on_change(cx.listener(|this, &volume, _, cx| {
        this.volume = volume;
        cx.notify();
    }))"#
    }),
    variant("examples.decimal_0_1", render, |_| {
        r#"treen::Slider::new("zoom").accessibility_label("Zoom")
    .range(0.5..=2.0).step(0.1).value(self.zoom)
    .on_change(cx.listener(|this, &zoom, _, cx| {
        this.zoom = zoom;
        cx.notify();
    }))"#
    }),
    variant("examples.vertical_slider", render, |_| {
        r#"treen::Slider::new("volume").axis(Axis::Vertical)
    .accessibility_label("Volume").value(self.volume)
    .on_change(cx.listener(|this, &volume, _, cx| {
        this.volume = volume;
        cx.notify();
    }))"#
    }),
    variant("examples.with_value", render, |_| {
        r#"let slider = Slider::new("volume").accessibility_label("音量")
    .value(self.volume)
    .on_change(cx.listener(|this, &v, _, cx| {
        this.volume = v;
        cx.notify();
    }));
v_flex().gap_2()
    .child(h_flex().justify_between()
        .child("音量")
        .child(format!("{:.0}%", self.volume)))
    .child(slider)"#
    }),
    variant(
        "examples.range_slider",
        |p, cx| {
            let [low, high] = p.examples.interval;
            let [a, b] = p.examples.committed;
            div()
                .flex()
                .flex_col()
                .w_full()
                .gap(cx.theme().space().s8)
                .child(format!(
                    "{low:.0} – {high:.0}    ·    {}  {a:.0} – {b:.0}",
                    tr("applied")
                ))
                .child(
                    Slider::between(p.id, [low, high])
                        .accessibility_label(tr("examples.range_slider"))
                        .on_change(cx.listener(|this, &v, _, cx| {
                            this.examples.interval = v;
                            cx.notify();
                        }))
                        .on_commit(cx.listener(|this, &v, _, cx| {
                            this.examples.committed = v;
                            cx.notify();
                        })),
                )
                .into_any_element()
        },
        |_| {
            r#"treen::Slider::between("limits", self.interval)
    .accessibility_label("Limits")
    .on_change(cx.listener(|this, &v, _, cx| {
        this.interval = v;
        cx.notify();
    }))
    .on_commit(cx.listener(|this, &v, _, cx| {
        this.committed = v;
        cx.notify();
    }))"#
        },
    ),
    variant(
        "examples.disabled",
        |_, _| {
            Slider::new("fixed")
                .accessibility_label(tr("volume"))
                .value(48.)
                .disabled(true)
                .into_any_element()
        },
        |_| {
            r#"treen::Slider::new("fixed").accessibility_label("Volume")
    .value(48.).disabled(true)"#
        },
    ),
];

fn render(p: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    let i = p.index;
    let value = p.examples.sliders[i];
    let label = tr(if i == 1 { "zoom" } else { "volume" });
    let slider = Slider::new(p.id)
        .accessibility_label(label.clone())
        .value(value)
        .on_change(cx.listener(move |this, &v, _, cx| {
            this.examples.sliders[i] = v;
            cx.notify();
        }));
    if i == 0 {
        return slider.into_any_element();
    }
    let (slider, readout) = match i {
        1 => (slider.range(0.5..=2.).step(0.1), format!("{value:.1}×")),
        2 => (slider.axis(Axis::Vertical), format!("{value:.0}%")),
        _ => (slider, format!("{value:.0}%")),
    };
    let root = div().w_full().flex().gap(cx.theme().space().s8);
    let root = if i == 2 {
        root.h_full().items_center().justify_center()
    } else {
        root.flex_col()
    };
    root.child(
        div()
            .flex()
            .gap(cx.theme().space().s12)
            .justify_between()
            .child(label)
            .child(readout),
    )
    .child(slider)
    .into_any_element()
}
