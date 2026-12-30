//! How hard the picked model thinks.

use gpui_kit::{
    component::{
        button::Button,
        menu::{DropdownMenu as _, PopupMenu, PopupMenuItem},
        Sizable as _,
    },
    *,
};
use rusty_app::models::{Effort, PickedModel};

use crate::rows::explained;

use super::ModelPicker;

impl ModelPicker {
    /// `None` when the model does not let anybody choose.
    pub(super) fn draw_effort(&self, cx: &Context<Self>) -> Option<impl IntoElement> {
        let model = self.picked.as_ref().and_then(PickedModel::one)?;
        if model.efforts.is_empty() {
            return None;
        }
        let (picker, now) = (cx.entity(), model.effort);
        let known = model.efforts.iter().copied().map(Some);
        let efforts: Vec<_> = std::iter::once(None).chain(known).collect();
        let button = Button::new("effort")
            .outline()
            .small()
            .dropdown_caret(true)
            .label(format!("Effort: {}", name(now)))
            .tooltip("How hard the model thinks")
            .dropdown_menu(move |menu, _, _| {
                let items = efforts.iter().map(|effort| {
                    let (picker, effort) = (picker.clone(), *effort);
                    PopupMenuItem::element(move |_, cx| {
                        explained(name(effort).into(), about(effort).into(), cx)
                    })
                    .checked(effort == now)
                    .on_click(move |_, window, cx| {
                        picker.update(cx, |picker, cx| picker.pick_effort(effort, window, cx));
                    })
                });
                items.fold(menu, PopupMenu::item)
            });
        Some(button)
    }
}

fn name(effort: Option<Effort>) -> &'static str {
    match effort {
        None => "Usual",
        Some(Effort::Low) => "Low",
        Some(Effort::Medium) => "Medium",
        Some(Effort::High) => "High",
        Some(Effort::ExtraHigh) => "Extra high",
        Some(Effort::Max) => "Max",
    }
}

fn about(effort: Option<Effort>) -> &'static str {
    match effort {
        None => "As much thinking as the provider finds right",
        Some(Effort::Low) => "Fast, for simple tasks",
        Some(Effort::Medium) => "Some thinking",
        Some(Effort::High) => "A lot of thinking, for hard tasks",
        Some(Effort::ExtraHigh) => "Even more thinking. Slower, and uses more",
        Some(Effort::Max) => "As much as the model can. The slowest, and uses the most",
    }
}
