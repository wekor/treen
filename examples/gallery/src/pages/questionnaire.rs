//! Questionnaires keep independent drafts when switching between preview and code.

use treen::gpui::prelude::FluentBuilder as _;
use treen::gpui::*;
use treen::rust_i18n;
use treen::{
    Questionnaire, QuestionnaireAnswer, QuestionnaireChoice, QuestionnaireItem, QuestionnaireSchemaError,
    QuestionnaireShortcuts, QuestionnaireState,
};

use super::{Preview, Variant, note, variant};
use crate::{Gallery, tr};

pub(crate) const USAGE: Variant = variant("usage", project, |_| {
    r#"use treen::{Questionnaire, QuestionnaireItem, QuestionnaireState};

let project = window.use_keyed_state("project", cx, |_, cx| {
    let item = QuestionnaireItem::new("project", "Project")
        .required(true)
        .input("Project", "Enter a project name");
    QuestionnaireState::new([item], cx).map(|state| cx.new(|_| state))
});

match project.read(cx) {
    Ok(state) => Questionnaire::new(state)
        .show_progress(false)
        .on_submit(|answers, _, _| println!("{answers:?}"))
        .into_any_element(),
    Err(error) => treen::error_alert(error.to_string()),
}"#
});

pub(crate) const VARIANTS: &[Variant] = &[
    variant("examples.demo", plan, |_| {
        r#"use treen::{Questionnaire, QuestionnaireChoice, QuestionnaireItem,
    QuestionnaireShortcuts, QuestionnaireState};

let plan = window.use_keyed_state("plan", cx, |_, cx| {
    let items = [
        QuestionnaireItem::new("feature", "What should we build next?")
            .description("Pick one feature or suggest your own.")
            .required(true)
            .choices([
                QuestionnaireChoice::new("search", "Full-text search")
                    .description("Search across file names and document contents."),
                QuestionnaireChoice::new("history", "Version history")
                    .description("Compare changes and restore an earlier version."),
                QuestionnaireChoice::new("offline", "Offline editing")
                    .description("Keep working without a connection and sync later."),
            ])
            .input("Another feature", "Describe another feature…"),
        QuestionnaireItem::new("platforms", "Which platforms should we support first?")
            .multiple(true)
            .choices([("mac", "macOS"), ("win", "Windows"), ("linux", "Linux")]),
        QuestionnaireItem::new("start", "When should work begin?")
            .required(true)
            .choices([("now", "This week"), ("next", "Next month"), ("later", "Backlog")]),
    ];
    QuestionnaireState::new(items, cx).map(|state| cx.new(|_| state))
});

let state = match plan.read(cx) {
    Ok(state) => state,
    Err(error) => return treen::error_alert(error.to_string()),
};
let reset = state.clone();
Questionnaire::new(state)
    .shortcuts(QuestionnaireShortcuts::Letters)
    .submit_label("Save plan")
    .on_submit(move |answers, window, cx| {
        println!("{answers:?}");
        reset.update(cx, |s, cx| s.reset(window, cx));
    })
    .into_any_element()"#
    }),
    variant("examples.validation", review, |_| {
        r#"use treen::{Questionnaire, QuestionnaireChoice, QuestionnaireItem,
    QuestionnaireShortcuts, QuestionnaireState};

let checks = window.use_keyed_state("checks", cx, |_, cx| {
    let item = QuestionnaireItem::new("checks", "Which checks should run before release?")
        .required(true).multiple(true)
        .choices([
            QuestionnaireChoice::new("tests", "Unit tests").default_checked(true),
            QuestionnaireChoice::new("performance", "Performance tests"),
            QuestionnaireChoice::new("accessibility", "Accessibility review"),
            QuestionnaireChoice::new("devices", "Device tests").disabled(true),
        ])
        .validate(|answer| {
            if answer.choices.len() < 2 {
                return Err("Select at least two checks.".into());
            }
            Ok(())
        });
    QuestionnaireState::new([item], cx).map(|state| cx.new(|_| state))
});

match checks.read(cx) {
    Ok(state) => Questionnaire::new(state)
        .shortcuts(QuestionnaireShortcuts::Numbers)
        .show_progress(false)
        .on_submit(|answers, _, _| println!("{answers:?}"))
        .into_any_element(),
    Err(error) => treen::error_alert(error.to_string()),
}"#
    }),
];

pub(super) type Example = Result<Entity<QuestionnaireState>, SharedString>;

pub(crate) fn create(items: impl IntoIterator<Item = QuestionnaireItem>, cx: &mut App) -> Example {
    let state = QuestionnaireState::new(items, cx).map_err(|error| {
        let message = match error {
            QuestionnaireSchemaError::DuplicateItem(item) => rust_i18n::t!("questionnaire.duplicate_item", item = item),
            QuestionnaireSchemaError::DuplicateChoice { item, choice } => {
                rust_i18n::t!("questionnaire.duplicate_choice", item = item, choice = choice)
            }
            QuestionnaireSchemaError::NoEnabledAnswer(item) => {
                rust_i18n::t!("questionnaire.no_enabled_answer", item = item)
            }
        };
        SharedString::from(message.into_owned())
    })?;
    Ok(cx.new(|_| state))
}

fn preview(example: &Example, build: impl FnOnce(&Entity<QuestionnaireState>) -> Questionnaire) -> AnyElement {
    match example {
        Ok(state) => build(state).max_w(px(440.)).into_any_element(),
        Err(message) => treen::error_alert(message.clone()),
    }
}

fn missing_answer(window: &mut Window, cx: &mut App) {
    treen::push_notification(
        window,
        treen::Notification::error(tr("questionnaire.missing_answer")),
        cx,
    );
}

fn feature_label(answers: &[QuestionnaireAnswer]) -> Option<SharedString> {
    let answer = answers.iter().find(|answer| answer.name == "feature")?;
    if let Some(text) = &answer.text {
        return Some(text.clone());
    }
    let value = answer.choices.first()?;
    Some(tr(&format!("questionnaire.{value}")))
}

fn project(p: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    let example = p.examples.usage_questionnaire.get_or_init(|| {
        let item = QuestionnaireItem::new("project", tr("project"))
            .required(true)
            .input(tr("project"), tr("enter"));
        create([item], cx)
    });
    preview(example, |state| {
        Questionnaire::new(state)
            .show_progress(false)
            .when(p.compact, |survey| survey.gap_2())
            .on_submit(|answers, window, cx| {
                if let Some(name) = answers.first().and_then(|answer| answer.text.clone()) {
                    note(name, window, cx);
                } else {
                    missing_answer(window, cx);
                }
            })
    })
}

fn plan(p: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    if p.compact {
        return project(p, cx);
    }
    let example = p.examples.questionnaire_plan.get_or_init(|| {
        let items = [
            QuestionnaireItem::new("feature", tr("questionnaire.feature"))
                .description(tr("questionnaire.hint"))
                .required(true)
                .choices(["search", "history", "offline"].map(|key| {
                    QuestionnaireChoice::new(key, tr(&format!("questionnaire.{key}")))
                        .description(tr(&format!("questionnaire.{key}_hint")))
                }))
                .input(tr("questionnaire.other"), tr("questionnaire.placeholder")),
            QuestionnaireItem::new("platforms", tr("questionnaire.platforms"))
                .description(tr("questionnaire.optional"))
                .multiple(true)
                .choices([("mac", "macOS"), ("win", "Windows"), ("linux", "Linux")]),
            QuestionnaireItem::new("start", tr("questionnaire.start"))
                .required(true)
                .choices(["now", "next", "later"].map(|key| (key, tr(&format!("questionnaire.{key}"))))),
        ];
        create(items, cx)
    });
    preview(example, |state| {
        let reset = state.clone();
        Questionnaire::new(state)
            .shortcuts(QuestionnaireShortcuts::Letters)
            .submit_label(tr("questionnaire.save"))
            .on_submit(move |answers, window, cx| {
                let Some(feature) = feature_label(answers) else {
                    missing_answer(window, cx);
                    return;
                };
                note(format!("{} · {feature}", tr("questionnaire.saved")).into(), window, cx);
                reset.update(cx, |state, cx| state.reset(window, cx));
            })
    })
}

fn review(p: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    let example = p.examples.questionnaire_review.get_or_init(|| {
        let item = QuestionnaireItem::new("checks", tr("questionnaire.review"))
            .required(true)
            .multiple(true)
            .choices([
                QuestionnaireChoice::new("tests", tr("questionnaire.tests")).default_checked(true),
                QuestionnaireChoice::new("performance", tr("questionnaire.performance")),
                QuestionnaireChoice::new("accessibility", tr("questionnaire.accessibility")),
                QuestionnaireChoice::new("devices", tr("questionnaire.devices")).disabled(true),
            ])
            .validate(|answer| {
                if answer.choices.len() < 2 {
                    return Err(tr("questionnaire.minimum"));
                }
                Ok(())
            });
        create([item], cx)
    });
    preview(example, |state| {
        Questionnaire::new(state)
            .show_progress(false)
            .shortcuts(QuestionnaireShortcuts::Numbers)
            .on_submit(|_, window, cx| note(tr("applied"), window, cx))
    })
}
