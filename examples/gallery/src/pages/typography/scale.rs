use treen::{Typography, gpui::FontWeight, prelude::*, v_flex};

pub fn type_scale(cx: &App) -> impl IntoElement {
    let headings = [
        (36., "城市漫步指南", "A city on foot"),
        (30., "沿着河岸去看日落", "A walk along the river"),
        (24., "从老码头出发", "Start at the old pier"),
        (20., "穿过周末市集", "Through the weekend market"),
        (18., "桥下的咖啡店", "Coffee under the bridge"),
        (16., "靠窗的位置", "A seat by the window"),
    ];
    let chinese = &*treen::rust_i18n::locale() == "zh-CN";
    let body = if chinese {
        "傍晚六点，阳光从桥洞里穿过来，刚好落在窗边的木桌上。要是赶上渡轮靠岸，还能听见河对岸传来的汽笛声。"
    } else {
        "At six, the last light slips under the bridge and falls across the wooden table. From the window you can watch the ferry pull in across the river."
    };

    let s = cx.theme().space();
    let scale = cx.theme().font().scale();
    let mut column = v_flex().gap(s.s20);
    for (i, (size, zh, en)) in headings.into_iter().enumerate() {
        let heading = Typography::heading(("heading", i), i + 1, if chinese { zh } else { en })
            .text_size(px(size * scale))
            .font_weight(FontWeight::SEMIBOLD)
            .line_height(relative(1.25));
        column = column.child(heading);
    }
    column.child(
        Typography::body(body)
            .text_base()
            .line_height(relative(1.65))
            .selectable(true),
    )
}
