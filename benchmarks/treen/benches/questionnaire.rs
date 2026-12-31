//! Build a questionnaire and submit its default answers without visiting every page.

use gpui::{AppContext as _, TestAppContext};
use std::{cell::Cell, hint::black_box, rc::Rc};
use treen_base::questionnaire::{QuestionnaireChoice, QuestionnaireControls, QuestionnaireItem, QuestionnaireState};

#[cfg(feature = "memory")]
#[global_allocator]
static ALLOCATOR: harness::memory::CountingAllocator = harness::memory::CountingAllocator::new(std::alloc::System);

#[cfg(feature = "memory")]
fn measure<T>(run: impl FnOnce() -> T) -> (T, (u64, u64)) {
    let start = harness::memory::stats();
    let result = run();
    let end = harness::memory::stats();
    (
        result,
        (
            end.allocations - start.allocations,
            end.allocated_bytes - start.allocated_bytes,
        ),
    )
}

#[cfg(not(feature = "memory"))]
fn measure<T>(run: impl FnOnce() -> T) -> (T, std::time::Duration) {
    let start = std::time::Instant::now();
    let result = run();
    (result, start.elapsed())
}

fn main() {
    for count in [3, 1000] {
        let mut app = TestAppContext::single();
        let cx = app.add_empty_window();
        let last = (count - 1).to_string();
        let delivered = Rc::new(Cell::new(0));
        let mut mount = Vec::with_capacity(100);
        let mut submit = Vec::with_capacity(100);
        for i in 0..110 {
            let items = (0..count)
                .map(|id| {
                    QuestionnaireItem::new(id.to_string(), "Choose a platform")
                        .required(true)
                        .choices(
                            ["macOS", "Windows", "Linux", "Web"]
                                .map(|label| QuestionnaireChoice::new(label, label).default_checked(label == "Linux")),
                        )
                        .input("Other", "Platform")
                        .validate(|answer| {
                            assert_eq!(answer.choices, ["Linux"]);
                            Ok(())
                        })
                })
                .collect::<Vec<_>>();
            let (state, built) = measure(|| {
                cx.update(|w, cx| {
                    let state = cx.new(|cx| QuestionnaireState::new(items, cx).unwrap());
                    QuestionnaireControls::new(&state, w, cx).unwrap();
                    state
                })
            });
            let controls = cx.update(|w, cx| {
                state.update(cx, |s, cx| s.set_current(&last, w, cx));
                let mut controls = QuestionnaireControls::new(&state, w, cx).unwrap();
                let delivered = delivered.clone();
                controls.submit = Some(Rc::new(move |answers, _, _| {
                    delivered.set(black_box(answers).len());
                }));
                controls
            });
            let (_, submitted) = measure(|| cx.update(|w, cx| controls.confirm(w, cx)));
            assert_eq!(delivered.take(), count);
            drop((controls, state));
            cx.update(|_, _| {});
            if i >= 10 {
                mount.push(built);
                submit.push(submitted);
            }
        }
        for (phase, mut samples) in [("mount", mount), ("submit", submit)] {
            samples.sort_unstable();
            println!(
                "Questionnaire {phase} ({count} items) p50 {:?}, p95 {:?}",
                samples[49], samples[94]
            );
        }
    }
}
